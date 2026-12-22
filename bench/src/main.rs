// Copyright 2026 The png-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only

// Writes and reads a 512 × 512 RGBA image, and reads the stream that `png` wrote of it (the path given, which
// bench/rust writes). bench/rust times the same work with the crate `png`.
use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};
use std::hint::black_box;
use std::time::Instant;

const SIDE: u32 = 512;
const RUNS: usize = 15;

// Smooth gradients with a little noise, like a photograph.
fn image() -> Vec<u8> {
    let mut state: u32 = 20261223;
    let mut out = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            state = state.wrapping_mul(1103515245).wrapping_add(12345);
            let noise = (state >> 16) % 8;
            out.push(((x + noise) / 2) as u8);
            out.push(((y + noise) / 2) as u8);
            out.push(((x + y) / 4) as u8);
            out.push(255);
        }
    }
    out
}

fn report(name: &str, best: u64) {
    println!("{:<28} {:>8} µs", name, best / 1000);
}

fn read(bytes: &[u8], want: &[u8]) -> u64 {
    let mut best = u64::MAX;
    for _ in 0..RUNS {
        let start = Instant::now();
        let mut d = Decoder::new(black_box(bytes));
        d.set_transformations(Transformations::IDENTITY);
        let mut r = d.read_info().unwrap();
        let mut buf = vec![0u8; r.output_buffer_size().unwrap()];
        r.next_frame(&mut buf).unwrap();
        best = best.min(start.elapsed().as_nanos() as u64);
        assert!(buf == want);
    }
    best
}

fn main() {
    let pixels = image();
    let mut bytes = Vec::new();
    let mut best = u64::MAX;
    for _ in 0..RUNS {
        let start = Instant::now();
        let mut out = Vec::new();
        let mut e = Encoder::new(&mut out, SIDE, SIDE);
        e.set_color(ColorType::Rgba);
        e.set_depth(BitDepth::Eight);
        let mut w = e.write_header().unwrap();
        w.write_image_data(black_box(&pixels)).unwrap();
        w.finish().unwrap();
        best = best.min(start.elapsed().as_nanos() as u64);
        bytes = out;
    }
    report("write", best);
    println!("{:<28} {:>8} bytes", "stream written", bytes.len());
    report("read own stream", read(&bytes, &pixels));
    if std::env::var("PNG_BENCH_PARTS").is_ok() {
        parts(&bytes);
    }
    if let Some(path) = std::env::args().nth(1) {
        let theirs = std::fs::read(path).unwrap();
        report("read stream of png", read(&theirs, &pixels));
    }
}

// Time the parts of a read: inflate alone, and the reconstruction of all rows.
fn parts(bytes: &[u8]) {
    let data = &bytes[8 + 25 + 8..bytes.len() - 16];
    let mut best = u64::MAX;
    let mut raw = vec![0u8; (SIDE as usize * 4 + 1) * SIDE as usize];
    for _ in 0..RUNS {
        let start = Instant::now();
        png_zlib::decompress(black_box(data), &mut raw).unwrap();
        best = best.min(start.elapsed().as_nanos() as u64);
    }
    report("part: inflate", best);
    let lb = (SIDE * 4) as usize;
    let mut best = u64::MAX;
    for _ in 0..RUNS {
        let start = Instant::now();
        let mut above = vec![0u8; lb];
        for y in 0..SIDE as usize {
            let at = y * (lb + 1);
            let mut row = raw[at + 1..at + 1 + lb].to_vec();
            png_filter::unfilter(raw[at], 4, &above, &mut row);
            above = row;
        }
        best = best.min(start.elapsed().as_nanos() as u64);
        black_box(&above);
    }
    report("part: unfilter", best);
}
