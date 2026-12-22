// Copyright 2026 The png-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! PNG images: a decoder for every color type and bit depth, with transparency and Adam7 interlacing, and an
//! encoder. The names follow the Rust crate `png` 0.18.
//!
//! The chunk stream, the choice of transformation and the order of rows are tested Rust in Rattle's dialect. They
//! call proved functions for what decides the pixels: the five filters, the header's fields and sizes, the expansion
//! of samples, palette and transparency, the merging of Adam7 passes, and the CRC of each chunk. zlib comes from
//! the verified zlib of Rattle's examples, through `png_zlib`. Streams that it can't read whole, such as one cut short
//! after the image data, go to the streaming decoder of miniz_oxide-rattle, which `png`'s leniency needs.
#![forbid(unsafe_code)]

use std::io;
mod decoder;
mod encoder;
pub use decoder::{Decoder, Limits, Reader};
pub use encoder::{Encoder, Writer};

/// The color types of section 11.2.2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorType {
    Grayscale = 0,
    Rgb = 2,
    Indexed = 3,
    GrayscaleAlpha = 4,
    Rgba = 6,
}

impl ColorType {
    /// Samples in one pixel.
    pub fn samples(self) -> usize {
        png_header::channels(self as u8) as usize
    }
    pub fn from_u8(n: u8) -> Option<ColorType> {
        match n {
            0 => Some(ColorType::Grayscale),
            2 => Some(ColorType::Rgb),
            3 => Some(ColorType::Indexed),
            4 => Some(ColorType::GrayscaleAlpha),
            6 => Some(ColorType::Rgba),
            _ => None,
        }
    }
}

/// Bits in one sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitDepth {
    One = 1,
    Two = 2,
    Four = 4,
    Eight = 8,
    Sixteen = 16,
}

impl BitDepth {
    pub fn from_u8(n: u8) -> Option<BitDepth> {
        match n {
            1 => Some(BitDepth::One),
            2 => Some(BitDepth::Two),
            4 => Some(BitDepth::Four),
            8 => Some(BitDepth::Eight),
            16 => Some(BitDepth::Sixteen),
            _ => None,
        }
    }
}

/// What the decoder does to rows before it returns them. `IDENTITY` gives the samples as they are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transformations {
    bits: u32,
}

impl Transformations {
    pub const IDENTITY: Transformations = Transformations { bits: 0 };
    /// Keep the high byte of each 16-bit sample.
    pub const STRIP_16: Transformations = Transformations { bits: 1 };
    /// Palette to RGB or RGBA, grayscale of fewer than 8 bits to 8, and tRNS to an alpha channel.
    pub const EXPAND: Transformations = Transformations { bits: 16 };
    pub fn normalize_to_color8() -> Transformations {
        Transformations { bits: 17 }
    }
    pub fn contains(self, other: Transformations) -> bool {
        self.bits & other.bits == other.bits
    }
    pub fn union(self, other: Transformations) -> Transformations {
        Transformations { bits: self.bits | other.bits }
    }
}

impl Default for Transformations {
    fn default() -> Transformations {
        Transformations::IDENTITY
    }
}

/// The filter that the encoder uses for each row. `Adaptive` tries the four predictors and keeps the one with the
/// smallest sum of bytes taken as signed, as `png` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    NoFilter,
    Sub,
    Up,
    Avg,
    Paeth,
    Adaptive,
}

impl Default for Filter {
    fn default() -> Filter {
        Filter::Adaptive
    }
}

/// What the header of an image says, and its palette and transparency.
#[derive(Clone, Debug, Default)]
pub struct Info {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    pub color_type: u8,
    pub interlaced: bool,
    pub palette: Option<Vec<u8>>,
    pub trns: Option<Vec<u8>>,
}

impl Info {
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    pub fn color(&self) -> ColorType {
        ColorType::from_u8(self.color_type).unwrap_or(ColorType::Grayscale)
    }
    pub fn depth(&self) -> BitDepth {
        BitDepth::from_u8(self.bit_depth).unwrap_or(BitDepth::Eight)
    }
}

/// The shape of a decoded frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputInfo {
    pub width: u32,
    pub height: u32,
    pub color_type: ColorType,
    pub bit_depth: BitDepth,
    pub line_size: usize,
}

impl OutputInfo {
    pub fn buffer_size(&self) -> usize {
        self.line_size * self.height as usize
    }
}

#[derive(Debug)]
pub enum DecodingError {
    IoError(io::Error),
    /// The stream breaks a rule of the format.
    Format(&'static str),
    /// A call with an argument that doesn't fit, such as a buffer too small.
    Parameter(&'static str),
    /// The image needs more memory than the limits allow.
    LimitsExceeded,
}

impl From<io::Error> for DecodingError {
    fn from(err: io::Error) -> Self {
        DecodingError::IoError(err)
    }
}

#[derive(Debug)]
pub enum EncodingError {
    IoError(io::Error),
    Format(&'static str),
    Parameter(&'static str),
    LimitsExceeded,
}

impl From<io::Error> for EncodingError {
    fn from(err: io::Error) -> Self {
        EncodingError::IoError(err)
    }
}

/// The eight bytes that start every PNG stream.
pub const SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// The CRC of a chunk covers its type and data.
pub(crate) fn chunk_crc(kind: &[u8; 4], data: &[u8]) -> u32 {
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(kind);
    hasher.update(data);
    hasher.finalize()
}
