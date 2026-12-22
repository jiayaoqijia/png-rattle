// Copyright 2026 The png-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Writes PNG streams by hand, with every color type and bit depth, random filter types, tRNS, palettes that are
//! short of the indices, Adam7, split IDAT chunks, ancillary chunks and damaged bytes, and what `png` 0.18.1 decodes
//! from each under four transformations. With `check`, reads streams that the port wrote and checks that `png`
//! decodes from them the pixels that the port meant.
use png::Transformations;
use std::io::{Read, Write};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const KINDS: [(u8, u8); 15] =
    [(0, 1), (0, 2), (0, 4), (0, 8), (0, 16), (2, 8), (2, 16), (3, 1), (3, 2), (3, 4), (3, 8), (4, 8), (4, 16), (6, 8), (6, 16)];

fn channels(color: u8) -> usize {
    match color {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        _ => 4,
    }
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut h = crc32fast::Hasher::new();
    h.update(kind);
    h.update(data);
    out.extend_from_slice(&h.finalize().to_be_bytes());
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let (pa, pb, pc) = ((p - a as i16).abs(), (p - b as i16).abs(), (p - c as i16).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Filter rows of `lb` bytes with random filter types, each row after its filter byte.
fn filter_rows(rng: &mut Rng, rows: &[Vec<u8>], bpp: usize, out: &mut Vec<u8>) {
    let mut above = vec![0u8; rows.first().map_or(0, |r| r.len())];
    for row in rows {
        let kind = rng.below(5) as u8;
        out.push(kind);
        for i in 0..row.len() {
            let a = if i >= bpp { row[i - bpp] } else { 0 };
            let c = if i >= bpp { above[i - bpp] } else { 0 };
            let b = above[i];
            let p = match kind {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((a as u16 + b as u16) / 2) as u8,
                _ => paeth(a, b, c),
            };
            out.push(row[i].wrapping_sub(p));
        }
        above = row.clone();
    }
}

/// A random value for one sample, often from a few values so that tRNS keys match.
fn sample(rng: &mut Rng, depth: u8, few: bool) -> u16 {
    let max = if depth == 16 { 65535 } else { (1u32 << depth) - 1 } as u64;
    if few { [0, max, max / 2, 1.min(max)][rng.below(4) as usize] as u16 } else { rng.below(max + 1) as u16 }
}

/// Pack a pixel row of samples into bytes.
fn pack(samples: &[u16], depth: u8) -> Vec<u8> {
    let mut out = Vec::new();
    if depth == 16 {
        for &s in samples {
            out.extend_from_slice(&s.to_be_bytes());
        }
    } else if depth == 8 {
        out.extend(samples.iter().map(|&s| s as u8));
    } else {
        let per = 8 / depth as usize;
        for chunk in samples.chunks(per) {
            let mut b = 0u8;
            for (j, &s) in chunk.iter().enumerate() {
                b |= (s as u8) << (8 - depth as usize * (j + 1));
            }
            out.push(b);
        }
    }
    out
}

fn image(rng: &mut Rng, k: usize, damage: bool) -> Vec<u8> {
    let (color, depth) = KINDS[k % KINDS.len()];
    let width = 1 + if rng.below(4) == 0 { rng.below(70) } else { rng.below(12) } as u32;
    let height = 1 + if rng.below(4) == 0 { rng.below(40) } else { rng.below(10) } as u32;
    let interlaced = rng.below(2) == 1;
    let ch = channels(color);
    let few = rng.below(2) == 0;
    let entries = 1 + rng.below(if color == 3 { 1u64 << depth } else { 1 }) as usize;
    // Pixels as samples, row by row.
    let pixel = |rng: &mut Rng| -> Vec<u16> { (0..ch).map(|_| sample(rng, depth, few)).collect() };
    let pixels: Vec<Vec<Vec<u16>>> = (0..height).map(|_| (0..width).map(|_| pixel(rng)).collect()).collect();
    let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[depth, color, 0, 0, interlaced as u8]);
    chunk(&mut png, b"IHDR", &ihdr);
    if rng.below(3) == 0 {
        chunk(&mut png, b"tEXt", b"Comment\0test");
    }
    if color == 3 || (color == 2 && rng.below(3) == 0) {
        let plte: Vec<u8> = (0..3 * entries).map(|_| rng.below(256) as u8).collect();
        chunk(&mut png, b"PLTE", &plte);
    }
    if rng.below(2) == 0 {
        let trns: Vec<u8> = match color {
            0 => sample(rng, depth, true).to_be_bytes().to_vec(),
            2 => (0..3).flat_map(|_| sample(rng, depth, true).to_be_bytes()).collect(),
            3 => (0..rng.below(entries as u64 + 2)).map(|_| rng.below(256) as u8).collect(),
            _ => vec![1, 2],
        };
        if !trns.is_empty() {
            chunk(&mut png, b"tRNS", &trns);
        }
    }
    // Rows of packed samples, in passes if interlaced.
    let bits = ch * depth as usize;
    let bpp = (bits + 7) / 8;
    let mut raw = Vec::new();
    let row_of = |xs: &[Vec<u16>]| pack(&xs.iter().flatten().copied().collect::<Vec<_>>(), depth);
    if interlaced {
        for (x0, y0, dx, dy) in [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)] {
            let rows: Vec<Vec<u8>> = (y0..height as usize)
                .step_by(dy)
                .map(|y| {
                    let xs: Vec<Vec<u16>> = (x0..width as usize).step_by(dx).map(|x| pixels[y][x].clone()).collect();
                    row_of(&xs)
                })
                .filter(|r| !r.is_empty())
                .collect();
            filter_rows(rng, &rows, bpp, &mut raw);
        }
    } else {
        let rows: Vec<Vec<u8>> = pixels.iter().map(|p| row_of(p)).collect();
        filter_rows(rng, &rows, bpp, &mut raw);
    }
    let z = miniz_oxide::deflate::compress_to_vec_zlib(&raw, rng.below(10) as u8);
    let parts = 1 + rng.below(3) as usize;
    let size = z.len().div_ceil(parts).max(1);
    for part in z.chunks(size) {
        chunk(&mut png, b"IDAT", part);
    }
    chunk(&mut png, b"IEND", &[]);
    if damage {
        match rng.below(3) {
            0 => {
                let at = 8 + rng.below(png.len() as u64 - 8) as usize;
                png[at] ^= 1 << rng.below(8);
            }
            1 => {
                let n = 8 + rng.below(png.len() as u64 - 8) as usize;
                png.truncate(n);
            }
            _ => {
                // A valid CRC over damaged image data.
                let start = png.windows(4).position(|w| w == b"IDAT").unwrap() - 4;
                let len = u32::from_be_bytes(png[start..start + 4].try_into().unwrap()) as usize;
                if len > 0 {
                    let at = start + 8 + rng.below(len as u64) as usize;
                    png[at] ^= 1 << rng.below(8);
                    let mut h = crc32fast::Hasher::new();
                    h.update(&png[start + 4..start + 8 + len]);
                    let crc = h.finalize().to_be_bytes();
                    png[start + 8 + len..start + 12 + len].copy_from_slice(&crc);
                }
            }
        }
    }
    png
}

fn decode(png: &[u8], t: Transformations) -> Option<(u8, u8, Vec<u8>)> {
    let mut d = png::Decoder::new(std::io::Cursor::new(png));
    d.set_transformations(t);
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    Some((info.color_type as u8, info.bit_depth as u8, buf))
}

fn put(out: &mut Vec<u8>, data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
}

fn take<'a>(b: &mut &'a [u8]) -> &'a [u8] {
    let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
    let d = &b[4..4 + n];
    *b = &b[4 + n..];
    d
}

fn main() {
    let ts = [
        Transformations::IDENTITY,
        Transformations::EXPAND,
        Transformations::STRIP_16,
        Transformations::normalize_to_color8(),
    ];
    if std::env::args().nth(1).as_deref() == Some("check") {
        let mut input = Vec::new();
        std::io::stdin().read_to_end(&mut input).unwrap();
        let mut b = input.as_slice();
        let (mut n, mut bad) = (0, 0);
        while !b.is_empty() {
            let png = take(&mut b);
            let color = b[0];
            let depth = b[1];
            b = &b[2..];
            let want = take(&mut b);
            match decode(png, Transformations::IDENTITY) {
                Some((c, d, got)) if c == color && d == depth && got == want => {}
                _ => bad += 1,
            }
            n += 1;
        }
        println!("png 0.18.1 read {n} streams that the port wrote: {} the same, {bad} different", n - bad);
        std::process::exit(if bad == 0 && n > 0 { 0 } else { 1 });
    }
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut out = Vec::new();
    let cases = 3000;
    for k in 0..cases {
        let damage = k % 5 == 4;
        let png = image(&mut rng, k, damage);
        put(&mut out, &png);
        out.push(damage as u8);
        for t in ts {
            match decode(&png, t) {
                Some((c, d, buf)) => {
                    out.extend_from_slice(&[1, c, d]);
                    put(&mut out, &buf);
                }
                None => {
                    out.extend_from_slice(&[0, 0, 0]);
                    put(&mut out, &[]);
                }
            }
        }
    }
    std::io::stdout().write_all(&out).unwrap();
}
