// Copyright 2026 The png-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
use super::{chunk_crc, BitDepth, ColorType, DecodingError, Info, OutputInfo, Transformations, SIGNATURE};
use miniz_oxide::inflate::stream::{inflate, InflateState};
use miniz_oxide::{DataFormat, MZFlush, MZStatus};
use std::io::Read;

type Result<T> = std::result::Result<T, DecodingError>;

/// The most bytes that the decoder holds for one image: its compressed and its filtered data, and the output.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub bytes: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { bytes: 64 << 20 }
    }
}

/// Reads the chunks before the image data, then hands over to a `Reader`.
pub struct Decoder<R: Read> {
    r: R,
    transform: Transformations,
    limits: Limits,
    ignore_crc: bool,
}

impl<R: Read> Decoder<R> {
    pub fn new(r: R) -> Decoder<R> {
        Decoder::new_with_limits(r, Limits::default())
    }
    pub fn new_with_limits(r: R, limits: Limits) -> Decoder<R> {
        Decoder { r, transform: Transformations::IDENTITY, limits, ignore_crc: false }
    }
    pub fn set_transformations(&mut self, transform: Transformations) {
        self.transform = transform;
    }
    pub fn set_limits(&mut self, limits: Limits) {
        self.limits = limits;
    }
    pub fn ignore_checksums(&mut self, ignore: bool) {
        self.ignore_crc = ignore;
    }

    /// Read the signature and the chunks up to the first IDAT.
    pub fn read_info(mut self) -> Result<Reader<R>> {
        let mut sig = [0u8; 8];
        self.r.read_exact(&mut sig)?;
        if sig != SIGNATURE {
            return Err(DecodingError::Format("not a PNG signature"));
        }
        let mut input = Input { r: self.r, budget: self.limits.bytes, ignore_crc: self.ignore_crc };
        let (length, kind) = input.header()?;
        if &kind != b"IHDR" {
            return Err(DecodingError::Format("IHDR is not the first chunk"));
        }
        let data = input.body(length, &kind)?;
        let (width, height, bit_depth, color_type, interlaced) =
            png_header::header(&data).ok_or(DecodingError::Format("invalid IHDR"))?;
        let mut info = Info { width, height, bit_depth, color_type, interlaced, palette: None, trns: None };
        loop {
            let (length, kind) = input.header()?;
            if &kind == b"IDAT" {
                return Ok(Reader {
                    input,
                    info,
                    transform: self.transform,
                    first: Some(length),
                    pending: *b"IDAT",
                    decoded: false,
                    finished: false,
                });
            }
            let data = input.body(length, &kind)?;
            match &kind {
                b"IHDR" => return Err(DecodingError::Format("a second IHDR")),
                b"IEND" => return Err(DecodingError::Format("no image data")),
                b"PLTE" => {
                    if info.palette.is_some() {
                        return Err(DecodingError::Format("a second PLTE"));
                    }
                    if data.len() < 3 || data.len() > 768 {
                        return Err(DecodingError::Format("PLTE of a wrong length"));
                    }
                    info.palette = Some(data);
                }
                b"tRNS" => {
                    // A tRNS that breaks a rule is ignored, as `png` ignores bad ancillary chunks.
                    if (1..=256).contains(&data.len()) && info.trns.is_none() {
                        info.trns = transparency(&info, data);
                    }
                }
                _ => {
                    if kind[0] & 32 == 0 {
                        return Err(DecodingError::Format("an unknown critical chunk"));
                    }
                }
            }
        }
    }
}

/// The transparency of a tRNS chunk, as `png` keeps it: one sample's low byte for grayscale and truecolor of fewer
/// than 16 bits, the whole chunk otherwise.
fn transparency(info: &Info, data: Vec<u8>) -> Option<Vec<u8>> {
    let narrow = info.bit_depth < 16;
    match info.color_type {
        0 if data.len() >= 2 => Some(if narrow { vec![data[1]] } else { data }),
        2 if data.len() >= 6 => Some(if narrow { vec![data[1], data[3], data[5]] } else { data }),
        3 if info.palette.is_some() => Some(data),
        _ => None,
    }
}

/// Chunks read from a stream, within a budget of bytes.
struct Input<R: Read> {
    r: R,
    budget: usize,
    ignore_crc: bool,
}

impl<R: Read> Input<R> {
    fn header(&mut self) -> Result<(u32, [u8; 4])> {
        let mut head = [0u8; 8];
        self.r.read_exact(&mut head)?;
        let length = png_header::be32(&head, 0).ok_or(DecodingError::Format("short chunk"))?;
        if length > 0x7fff_ffff {
            return Err(DecodingError::Format("chunk length over 2^31 - 1"));
        }
        Ok((length, [head[4], head[5], head[6], head[7]]))
    }
    fn body(&mut self, length: u32, kind: &[u8; 4]) -> Result<Vec<u8>> {
        let n = length as usize;
        if n > self.budget {
            return Err(DecodingError::LimitsExceeded);
        }
        self.budget -= n;
        let mut data = vec![0u8; n];
        self.r.read_exact(&mut data)?;
        let mut crc = [0u8; 4];
        self.r.read_exact(&mut crc)?;
        let stored = png_header::be32(&crc, 0).ok_or(DecodingError::Format("short chunk"))?;
        if !self.ignore_crc && stored != chunk_crc(kind, &data) {
            if kind[0] & 32 == 0 {
                return Err(DecodingError::Format("CRC mismatch"));
            }
            // An ancillary chunk with a bad CRC is skipped, as `png` skips it by default.
            return Ok(Vec::new());
        }
        Ok(data)
    }
}

/// Decodes the image of a stream whose header has been read.
pub struct Reader<R: Read> {
    input: Input<R>,
    info: Info,
    transform: Transformations,
    first: Option<u32>,
    pending: [u8; 4],
    decoded: bool,
    finished: bool,
}

impl<R: Read> Reader<R> {
    pub fn info(&self) -> &Info {
        &self.info
    }

    /// Color type and bit depth of the rows that `next_frame` writes.
    pub fn output_color_type(&self) -> (ColorType, BitDepth) {
        let t = self.transform;
        let info = &self.info;
        let expand = t.contains(Transformations::EXPAND);
        let mut depth = info.bit_depth;
        if depth == 16 && t.contains(Transformations::STRIP_16) {
            depth = 8;
        }
        if depth < 8 && expand {
            depth = 8;
        }
        let trns = info.trns.is_some();
        let color = match info.color_type {
            0 if expand && trns => ColorType::GrayscaleAlpha,
            2 if expand && trns => ColorType::Rgba,
            3 if expand && trns => ColorType::Rgba,
            3 if expand => ColorType::Rgb,
            c => ColorType::from_u8(c).unwrap_or(ColorType::Grayscale),
        };
        (color, BitDepth::from_u8(depth).unwrap_or(BitDepth::Eight))
    }

    /// Bytes in an output row of `width` pixels.
    pub fn output_line_size(&self, width: u32) -> Option<usize> {
        let (color, depth) = self.output_color_type();
        let bits = png_header::bits_per_pixel(color as u8, depth as u8);
        usize::try_from(png_header::line_bytes(width, bits)).ok()
    }

    /// Bytes that `next_frame` writes.
    pub fn output_buffer_size(&self) -> Option<usize> {
        let line = self.output_line_size(self.info.width)?;
        let size = line.checked_mul(self.info.height as usize)?;
        if size > isize::MAX as usize {
            return None;
        }
        Some(size)
    }

    /// Decode the image into `buf`, which must hold `output_buffer_size()` bytes.
    pub fn next_frame(&mut self, buf: &mut [u8]) -> Result<OutputInfo> {
        if self.decoded {
            return Err(DecodingError::Parameter("the image has been decoded"));
        }
        let required = self.output_buffer_size().ok_or(DecodingError::LimitsExceeded)?;
        if buf.len() < required {
            return Err(DecodingError::Parameter("output buffer too small"));
        }
        let info = self.info.clone();
        let (color, depth) = self.output_color_type();
        let line_size = self.output_line_size(info.width).ok_or(DecodingError::LimitsExceeded)?;
        if info.color_type == 3 && self.transform.contains(Transformations::EXPAND) && info.palette.is_none() {
            return Err(DecodingError::Format("indexed image without PLTE"));
        }

        // The compressed data: consecutive IDAT chunks.
        let mut compressed = Vec::new();
        let mut length = self.first.take().ok_or(DecodingError::Parameter("no image data"))?;
        loop {
            let data = self.input.body(length, b"IDAT")?;
            compressed.extend_from_slice(&data);
            // What follows the image data is read only by `finish`, as in `png`: a damaged or missing chunk header
            // there doesn't stop the image, but the end of the stream does.
            let mut head = [0u8; 8];
            self.input.r.read_exact(&mut head)?;
            let next = png_header::be32(&head, 0).unwrap_or(0);
            let kind = [head[4], head[5], head[6], head[7]];
            if &kind == b"IDAT" && next <= 0x7fff_ffff {
                length = next;
            } else {
                self.first = if next <= 0x7fff_ffff { Some(next) } else { None };
                self.pending = kind;
                break;
            }
        }

        let bits = png_header::bits_per_pixel(info.color_type, info.bit_depth);
        let needed = png_header::data_bytes(info.width, info.height, bits, info.interlaced);
        if needed > self.input.budget as u128 {
            return Err(DecodingError::LimitsExceeded);
        }
        let data = inflate_exactly(&compressed, needed as usize)?;
        let bpp = png_header::filter_bpp(bits);
        let out_bits = png_header::bits_per_pixel(color as u8, depth as u8);

        if !info.interlaced {
            let lb = png_header::line_bytes(info.width, bits) as usize;
            let mut above = vec![0u8; lb];
            let mut at = 0;
            let mut y = 0;
            while y < info.height as usize {
                let mut row = data[at + 1..at + 1 + lb].to_vec();
                if !png_filter::unfilter(data[at], bpp, &above, &mut row) {
                    return Err(DecodingError::Format("unknown filter type"));
                }
                let line = transform(&info, self.transform, &row, info.width)?;
                buf[y * line_size..y * line_size + line.len()].copy_from_slice(&line);
                above = row;
                at += 1 + lb;
                y += 1;
            }
        } else {
            let mut image = vec![0u8; required];
            let mut at = 0;
            let mut pass = 1u8;
            while pass <= 7 {
                let pw = png_header::pass_width(pass, info.width);
                let ph = png_header::pass_height(pass, info.height);
                if pw > 0 && ph > 0 {
                    let lb = png_header::line_bytes(pw, bits) as usize;
                    let mut above = vec![0u8; lb];
                    let mut j = 0;
                    while j < ph {
                        let mut row = data[at + 1..at + 1 + lb].to_vec();
                        if !png_filter::unfilter(data[at], bpp, &above, &mut row) {
                            return Err(DecodingError::Format("unknown filter type"));
                        }
                        let line = transform(&info, self.transform, &row, pw)?;
                        let y = (png_header::start_y(pass) + j * png_header::step_y(pass)) as usize;
                        let old = &image[y * line_size..(y + 1) * line_size];
                        let merged = merge_pass(old, &line, out_bits, pass, info.width)?;
                        image[y * line_size..(y + 1) * line_size].copy_from_slice(&merged);
                        above = row;
                        at += 1 + lb;
                        j += 1;
                    }
                }
                pass += 1;
            }
            buf[..required].copy_from_slice(&image);
        }
        self.decoded = true;
        Ok(OutputInfo { width: info.width, height: info.height, color_type: color, bit_depth: depth, line_size })
    }

    /// Read the chunks after the image data, up to IEND.
    pub fn finish(&mut self) -> Result<()> {
        if self.finished {
            return Ok(());
        }
        if !self.decoded {
            return Err(DecodingError::Parameter("finish before next_frame"));
        }
        let mut length = self.first.take().ok_or(DecodingError::Format("no IEND"))?;
        let mut kind = self.pending;
        loop {
            let data = self.input.body(length, &kind)?;
            if &kind == b"IEND" {
                self.finished = true;
                return Ok(());
            }
            if &kind == b"IDAT" {
                return Err(DecodingError::Format("IDAT chunks that are not consecutive"));
            }
            if kind[0] & 32 == 0 && &kind != b"PLTE" {
                return Err(DecodingError::Format("an unknown critical chunk"));
            }
            drop(data);
            let (next, k) = self.input.header()?;
            length = next;
            kind = k;
        }
    }
}

/// The first `needed` bytes of a zlib stream. More data after them is ignored, as `png` ignores it.
///
/// A whole, valid stream of exactly `needed` bytes goes through the verified decoder of `png_zlib`. Any other
/// stream, one that is cut short, damaged after the image data or longer, goes through the streaming decoder of
/// miniz_oxide-rattle, which stops after `needed` bytes as `png` does.
fn inflate_exactly(compressed: &[u8], needed: usize) -> Result<Vec<u8>> {
    let mut out = vec![0u8; needed];
    if needed == 0 {
        return Ok(out);
    }
    if let Ok(n) = png_zlib::decompress(compressed, &mut out) {
        if n == needed {
            return Ok(out);
        }
    }
    let mut state = InflateState::new(DataFormat::Zlib);
    let mut pos = 0;
    let mut written = 0;
    while written < needed {
        let r = inflate(&mut state, &compressed[pos..], &mut out[written..], MZFlush::Finish);
        pos += r.bytes_consumed;
        written += r.bytes_written;
        match r.status {
            Ok(MZStatus::StreamEnd) => {
                if written < needed {
                    return Err(DecodingError::Format("image data ends early"));
                }
            }
            Ok(MZStatus::Ok) => {
                if r.bytes_consumed == 0 && r.bytes_written == 0 {
                    return Err(DecodingError::Format("image data ends early"));
                }
            }
            Err(_) => {
                if written < needed {
                    return Err(DecodingError::Format("corrupt deflate stream"));
                }
            }
        }
    }
    Ok(out)
}

/// One row of `width` pixels, as the transformations give it.
fn transform(info: &Info, t: Transformations, row: &[u8], width: u32) -> Result<Vec<u8>> {
    let expand = t.contains(Transformations::EXPAND);
    let strip = info.bit_depth == 16 && t.contains(Transformations::STRIP_16);
    let w = width as usize;
    let depth = info.bit_depth;
    let channels = png_header::channels(info.color_type) as usize;
    let fail = DecodingError::Format("row too short");
    match info.color_type {
        3 if expand => {
            let plte = info.palette.as_deref().unwrap_or(&[]);
            let trns = info.trns.as_deref();
            png_pixels::expand_indexed(row, depth, w, plte, trns.unwrap_or(&[]), trns.is_some()).ok_or(fail)
        }
        0 if expand && depth < 8 => {
            let key = info.trns.as_deref().map(|k| k[0]);
            png_pixels::expand_gray(row, depth, w, key.is_some(), key.unwrap_or(0)).ok_or(fail)
        }
        0 | 2 if expand && info.trns.is_some() => {
            let key = info.trns.as_deref().unwrap_or(&[]);
            let size = channels * (depth as usize / 8);
            png_pixels::expand_keyed(row, size, w, depth == 16, strip, key).ok_or(fail)
        }
        0 | 2 | 4 | 6 if strip => png_pixels::strip16(row, w * channels).ok_or(fail),
        _ => Ok(row.to_vec()),
    }
}

/// An image row with the pixels of one Adam7 pass put in place.
fn merge_pass(old: &[u8], line: &[u8], bits: u32, pass: u8, width: u32) -> Result<Vec<u8>> {
    let x0 = png_header::start_x(pass) as u8;
    let dx = png_header::step_x(pass) as u8;
    let w = width as usize;
    let fail = DecodingError::Format("row too short");
    if bits >= 8 {
        return png_pixels::merge(old, line, (bits / 8) as usize, x0, dx, w).ok_or(fail);
    }
    // Samples of fewer than 8 bits: one to a byte, merged, and packed again.
    let depth = bits as u8;
    let pw = png_header::pass_width(pass, width) as usize;
    let a = png_pixels::unpack(old, depth, w).ok_or(DecodingError::Format("row too short"))?;
    let b = png_pixels::unpack(line, depth, pw).ok_or(DecodingError::Format("row too short"))?;
    let merged = png_pixels::merge(&a, &b, 1, x0, dx, w).ok_or(fail)?;
    Ok(pack(&merged, depth, old.len()))
}

/// Samples of `depth` bits packed into `n` bytes, the first in the high bits, and zero bits after the last.
fn pack(samples: &[u8], depth: u8, n: usize) -> Vec<u8> {
    let per = 8 / depth as usize;
    let mut out = vec![0u8; n];
    let mut i = 0;
    while i < samples.len() {
        let shift = 8 - depth as usize * (i % per + 1);
        out[i / per] |= samples[i] << shift;
        i += 1;
    }
    out
}
