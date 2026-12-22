// Copyright 2026 The png-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
use super::{chunk_crc, BitDepth, ColorType, EncodingError, Filter, Info, SIGNATURE};
use std::io::Write;

type Result<T> = std::result::Result<T, EncodingError>;

/// Collects the header of an image, then writes it.
pub struct Encoder<W: Write> {
    w: W,
    info: Info,
    filter: Filter,
}

impl<W: Write> Encoder<W> {
    /// An 8-bit RGB image of this size until the color and depth are set.
    pub fn new(w: W, width: u32, height: u32) -> Encoder<W> {
        let info = Info { width, height, bit_depth: 8, color_type: 2, interlaced: false, palette: None, trns: None };
        Encoder { w, info, filter: Filter::default() }
    }
    pub fn set_color(&mut self, color: ColorType) {
        self.info.color_type = color as u8;
    }
    pub fn set_depth(&mut self, depth: BitDepth) {
        self.info.bit_depth = depth as u8;
    }
    pub fn set_palette(&mut self, palette: Vec<u8>) {
        self.info.palette = Some(palette);
    }
    pub fn set_trns(&mut self, trns: Vec<u8>) {
        self.info.trns = Some(trns);
    }
    pub fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
    }

    /// Check the header and write the signature, IHDR, PLTE and tRNS.
    pub fn write_header(mut self) -> Result<Writer<W>> {
        let info = &self.info;
        if info.width == 0 || info.height == 0 || info.width > 0x7fff_ffff || info.height > 0x7fff_ffff {
            return Err(EncodingError::Format("zero or too large dimensions"));
        }
        if !png_header::valid(info.color_type, info.bit_depth) {
            return Err(EncodingError::Format("bit depth not allowed for the color type"));
        }
        if info.color_type == 3 {
            match &info.palette {
                Some(p) if p.len() >= 3 && p.len() <= 768 && p.len() % 3 == 0 => {}
                _ => return Err(EncodingError::Format("indexed image without a valid palette")),
            }
        }
        self.w.write_all(&SIGNATURE)?;
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&png_header::be32_bytes(info.width));
        ihdr.extend_from_slice(&png_header::be32_bytes(info.height));
        ihdr.push(info.bit_depth);
        ihdr.push(info.color_type);
        ihdr.extend_from_slice(&[0, 0, 0]);
        write_chunk(&mut self.w, b"IHDR", &ihdr)?;
        if let Some(p) = &info.palette {
            write_chunk(&mut self.w, b"PLTE", p)?;
        }
        if let Some(t) = &info.trns {
            write_chunk(&mut self.w, b"tRNS", t)?;
        }
        Ok(Writer { w: self.w, info: self.info, filter: self.filter, wrote_data: false, finished: false })
    }
}

/// Write one chunk: length, type, data and CRC.
fn write_chunk<W: Write>(w: &mut W, kind: &[u8; 4], data: &[u8]) -> Result<()> {
    if data.len() > 0x7fff_ffff {
        return Err(EncodingError::LimitsExceeded);
    }
    w.write_all(&png_header::be32_bytes(data.len() as u32))?;
    w.write_all(kind)?;
    w.write_all(data)?;
    w.write_all(&png_header::be32_bytes(chunk_crc(kind, data)))?;
    Ok(())
}

/// Writes the image data of an image whose header is written.
pub struct Writer<W: Write> {
    w: W,
    info: Info,
    filter: Filter,
    wrote_data: bool,
    finished: bool,
}

impl<W: Write> Writer<W> {
    pub fn write_chunk(&mut self, kind: [u8; 4], data: &[u8]) -> Result<()> {
        write_chunk(&mut self.w, &kind, data)
    }

    /// Filter, compress and write all rows of the image, then IEND. `data` holds the rows one after the other,
    /// each `line_bytes` long, in the color type and bit depth of the header.
    pub fn write_image_data(&mut self, data: &[u8]) -> Result<()> {
        if self.wrote_data {
            return Err(EncodingError::Parameter("image data written twice"));
        }
        let info = &self.info;
        let bits = png_header::bits_per_pixel(info.color_type, info.bit_depth);
        let lb = png_header::line_bytes(info.width, bits) as usize;
        let rows = info.height as usize;
        if data.len() != lb * rows {
            return Err(EncodingError::Parameter("image data of a wrong length"));
        }
        let bpp = png_header::filter_bpp(bits);
        let mut filtered = Vec::with_capacity((lb + 1) * rows);
        let zero = vec![0u8; lb];
        let mut y = 0;
        while y < rows {
            let row = &data[y * lb..(y + 1) * lb];
            let above = if y == 0 { &zero[..] } else { &data[(y - 1) * lb..y * lb] };
            let (kind, bytes) = choose(self.filter, bpp, above, row);
            filtered.push(kind);
            filtered.extend_from_slice(&bytes);
            y += 1;
        }
        let compressed = png_zlib::compress(&filtered, 6);
        for part in compressed.chunks(1 << 20) {
            write_chunk(&mut self.w, b"IDAT", part)?;
        }
        self.wrote_data = true;
        self.finish_inner()
    }

    fn finish_inner(&mut self) -> Result<()> {
        if !self.finished {
            write_chunk(&mut self.w, b"IEND", &[])?;
            self.w.flush()?;
            self.finished = true;
        }
        Ok(())
    }

    /// Write IEND if it isn't written yet.
    pub fn finish(mut self) -> Result<()> {
        if !self.wrote_data {
            return Err(EncodingError::Parameter("no image data"));
        }
        self.finish_inner()
    }
}

/// The filtered row for one filter type, or for `Adaptive` the one of Up, Sub, Average and Paeth whose bytes,
/// taken as signed, have the smallest sum of magnitudes (the later one on a tie, as `png` chooses).
fn choose(filter: Filter, bpp: usize, above: &[u8], row: &[u8]) -> (u8, Vec<u8>) {
    let one = |kind: u8| png_filter::filter(kind, bpp, above, row).unwrap_or_default();
    match filter {
        Filter::NoFilter => (0, one(0)),
        Filter::Sub => (1, one(1)),
        Filter::Up => (2, one(2)),
        Filter::Avg => (3, one(3)),
        Filter::Paeth => (4, one(4)),
        Filter::Adaptive => {
            let mut best = (0u8, Vec::new());
            let mut cost = u64::MAX;
            for kind in [2u8, 1, 3, 4] {
                let bytes = one(kind);
                let c = bytes.iter().map(|&b| (b as i8).unsigned_abs() as u64).sum::<u64>();
                if c <= cost {
                    cost = c;
                    best = (kind, bytes);
                    if c == 0 {
                        break;
                    }
                }
            }
            best
        }
    }
}
