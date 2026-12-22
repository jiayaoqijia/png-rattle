# Third-party sources

What is new here is under the [GNU General Public License, version 3](LICENSE). This page lists what comes from
elsewhere, and whose terms still hold for it.

## The Rust crate `png`

Copyright 2015 nwin and the image-rs developers, under the [MIT](licenses/png/LICENSE-MIT) or the
[Apache 2.0](licenses/png/LICENSE-APACHE) license.

| Files | Follow |
|:--|:--|
| `png/src/lib.rs` | The names of version 0.18.1's `ColorType`, `BitDepth`, `Transformations`, `Filter`, `Info`, `OutputInfo` and the two error types |
| `png/src/decoder.rs`, `png/src/encoder.rs` | The calls `Decoder::new`, `read_info`, `next_frame`, `Encoder::new`, `write_header`, `write_image_data` and their order, and which chunks the crate accepts, skips or refuses. The code is new |
| `png_pixels` | How the crate expands samples, palettes and tRNS, and which bytes of a tRNS chunk it keeps |
| `png/src/encoder.rs` | The crate's adaptive filter: the smallest sum of the filtered bytes taken as signed, ties to the later filter |

`tests/oracle` and `bench/rust` depend on the crate, and `cargo` downloads it. No copy of it is in this repository.

## The PNG specification

The chunk layout, the filters, Adam7 and the meaning of the header follow the
[PNG specification](https://www.w3.org/TR/png-3/) of the W3C. No text of it is copied here, beyond the names of fields
and chunks.

## crc32fast-rattle

[`crc32fast`](crc32fast) is a copy of the library of the same name in
[crc32fast-rattle](https://github.com/jiayaoqijia/crc32fast-rattle/tree/4712b4990c027b1213c249c1908061274d2d80c1), at
that commit, under GPL-3.0-only. It is itself a port of the Rust crate `crc32fast`, by Sam Rijs and Alex Crichton,
under [MIT](licenses/crc32fast/LICENSE-MIT) or [Apache 2.0](licenses/crc32fast/LICENSE-APACHE).

## The verified zlib of Rattle

`png_zlib` calls the zlib compressor and decompressor of
[Rattle's examples](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/examples/zlib),
under the Apache License 2.0. Bazel builds them from the Rattle checkout, and no copy of them is in this repository.

## miniz_oxide-rattle

[miniz_oxide-rattle](https://github.com/jiayaoqijia/miniz_oxide-rattle/tree/868144478e1e6e6c66d43946e396bb12c7f7e350)
gives the streaming decoder that reads damaged and truncated streams as `png` does, under GPL-3.0-only. Bazel fetches
it at that commit, and no copy of it is in this repository. It is itself a port of the Rust crate `miniz_oxide`, under
MIT, Zlib or Apache 2.0, whose notices it keeps.

## Needed to build

[Rattle](https://github.com/anthropics/rattle) and its standard library are under the Apache License 2.0. They aren't
part of this repository, but a program that you build contains parts of them.
