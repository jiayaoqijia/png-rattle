// Copyright 2026 The png-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Decodes each stream that the oracle wrote, under the four transformations, and compares with what `png` 0.18.1
//! decoded. Streams that `png` decoded are written again by this port's encoder, for the oracle to check.
use png::{BitDepth, ColorType, Decoder, Encoder, Filter, Transformations};
use std::io::{self, Cursor, Read};

/// A reader that hands over at most `self.1` bytes per call.
struct Pieces<'a>(&'a [u8], usize);
impl<'a> Read for Pieces<'a> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.1.min(b.len()).min(self.0.len());
        b[..n].copy_from_slice(&self.0[..n]);
        self.0 = &self.0[n..];
        Ok(n)
    }
}

fn take<'a>(b: &mut &'a [u8]) -> &'a [u8] {
    let n = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let d = &b[4..4 + n];
    *b = &b[4 + n..];
    d
}

fn decode(png: &[u8], t: Transformations, piece: usize) -> Option<(u8, u8, Vec<u8>)> {
    let mut d = Decoder::new(Pieces(png, piece));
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

/// Filters by hand, against the oracle's choice of rows: unfilter undoes filter for every type.
fn filters() -> usize {
    let mut n = 0;
    let mut seed: u32 = 7;
    let mut next = || {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        (seed >> 16) as u8
    };
    for bpp in 1..=8usize {
        for len in [0usize, 1, 7, 33] {
            let above: Vec<u8> = (0..len).map(|_| next()).collect();
            let row: Vec<u8> = (0..len).map(|_| next()).collect();
            for kind in 0..5u8 {
                let mut f = png_filter::filter(kind, bpp, &above, &row).unwrap();
                assert!(png_filter::unfilter(kind, bpp, &above, &mut f));
                assert_eq!(f, row);
                n += 1;
            }
        }
    }
    assert!(png_filter::filter(5, 1, &[], &[]).is_none());
    n
}

fn main() {
    let filters = filters();
    let args: Vec<String> = std::env::args().collect();
    let src = std::fs::read(&args[1]).unwrap();
    let ts = [
        Transformations::IDENTITY,
        Transformations::EXPAND,
        Transformations::STRIP_16,
        Transformations::normalize_to_color8(),
    ];
    let mut b = src.as_slice();
    let (mut streams, mut same, mut both_refused, mut differ) = (0, 0, 0, 0);
    let mut written = Vec::new();
    let mut encoded = 0;
    let mut k = 0;
    while !b.is_empty() {
        let png = take(&mut b);
        let _damaged = b[0] == 1;
        b = &b[1..];
        streams += 1;
        for (j, t) in ts.iter().enumerate() {
            let ok = b[0] == 1;
            let (c, d) = (b[1], b[2]);
            b = &b[3..];
            let want = take(&mut b);
            let piece = [1usize, 7, 4096][(k + j) % 3];
            let got = decode(png, *t, piece);
            match (&got, ok) {
                (Some((gc, gd, buf)), true) if *gc == c && *gd == d && buf.as_slice() == want => same += 1,
                (None, false) => both_refused += 1,
                _ => {
                    differ += 1;
                    if differ <= 10 {
                        eprintln!("stream {k} transformation {j}: png {} this port {}", ok, got.is_some());
                    }
                }
            }
            // Write the stored samples again with each filter in turn, for the oracle to read back.
            if j == 0 && ok {
                if let Some((gc, gd, buf)) = &got {
                    let r = Decoder::new(Cursor::new(png)).read_info().unwrap();
                    let info = r.info().clone();
                    let mut out = Vec::new();
                    let mut e = Encoder::new(&mut out, info.width, info.height);
                    e.set_color(ColorType::from_u8(*gc).unwrap());
                    e.set_depth(BitDepth::from_u8(*gd).unwrap());
                    if let Some(p) = &info.palette {
                        if p.len() % 3 == 0 {
                            e.set_palette(p.clone());
                        }
                    }
                    e.set_filter([Filter::Adaptive, Filter::NoFilter, Filter::Sub, Filter::Up, Filter::Avg, Filter::Paeth][k % 6]);
                    if !info.interlaced {
                        if let Ok(mut w) = e.write_header() {
                            w.write_image_data(buf).unwrap();
                            w.finish().unwrap();
                            // This port reads its own stream back.
                            assert_eq!(decode(&out, Transformations::IDENTITY, 4096).as_ref(), got.as_ref());
                            put(&mut written, &out);
                            written.extend_from_slice(&[*gc, *gd]);
                            put(&mut written, buf);
                            encoded += 1;
                        }
                    }
                }
            }
        }
        k += 1;
    }
    std::fs::write(&args[2], &written).unwrap();
    println!(
        "{filters} filter round trips; {streams} streams under 4 transformations: {same} decoded as png 0.18.1 decodes them, {both_refused} refused by both, {differ} different; {encoded} written again"
    );
    std::process::exit(if differ == 0 { 0 } else { 1 });
}
