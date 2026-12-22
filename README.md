<p align="center">
  <img src="docs/logo.svg" width="112" alt="" />
</p>

<h1 align="center">png-rattle</h1>

<p align="center">
  <strong>PNG images of every color type and bit depth, with the filters, sizes, pixels and zlib proved</strong>
  <br />
  The Rust crate <a href="https://github.com/image-rs/image-png"><code>png</code></a>, rewritten in <a href="https://github.com/anthropics/rattle">Rattle</a>
</p>

<p align="center">
  <a href="#formal-verification"><img src="https://img.shields.io/badge/proofs-machine--checked-brightgreen" alt="proofs: machine-checked" /></a>
  <img src="https://img.shields.io/badge/unsafe-none-brightgreen" alt="unsafe: none" />
  <img src="https://img.shields.io/badge/axioms-none-brightgreen" alt="axioms: none" />
  <a href="#tests"><img src="https://img.shields.io/badge/tested%20against%20png%200.18.1-3000%20streams%2C%200%20different-blue" alt="tested against png 0.18.1: 3000 streams, 0 different" /></a>
  <a href="#security"><img src="https://img.shields.io/badge/status-research%2C%20unaudited-orange" alt="status: research, unaudited" /></a>
</p>

<p align="center">
  <a href="https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56"><img src="https://img.shields.io/badge/Rattle-3237c1496-blue?logo=anthropic&amp;logoColor=white" alt="Rattle: 3237c1496" /></a>
  <a href="https://github.com/image-rs/image-png"><img src="https://img.shields.io/badge/port%20of-png-dea584?logo=rust&amp;logoColor=white" alt="port of: png" /></a>
  <img src="https://img.shields.io/badge/platform-x86--64%20Linux-555555?logo=linux&amp;logoColor=white" alt="platform: x86-64 Linux" />
  <a href="#use-it-with-an-ai-model"><img src="https://img.shields.io/badge/AI%20skill-included-d97757?logo=claude&amp;logoColor=white" alt="AI skill: included" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-a42e2b?logo=gnu&amp;logoColor=white" alt="license: GPL-3.0" /></a>
</p>

<p align="center">
  <a href="#quickstart">Quickstart</a> &middot;
  <a href="#formal-verification">Formal verification</a> &middot;
  <a href="#what-it-took">What it took</a> &middot;
  <a href="#design">Design</a> &middot;
  <a href="#api">API</a> &middot;
  <a href="#tests">Tests</a> &middot;
  <a href="#benchmarks">Benchmarks</a> &middot;
  <a href="#use-it-with-an-ai-model">AI skill</a> &middot;
  <a href="#faq">FAQ</a>
</p>

---

> [!WARNING]
> **This is a research project, and it isn't ready for production.** Rattle is itself a research preview, and
> nobody has audited this code for security. The interface may change without notice. Use it on inputs that you trust.

> [!IMPORTANT]
> **Tested, but not proved:** the chunk code in `png` itself: which chunks the decoder reads, skips or refuses, the
> order of rows and Adam7 passes, the choice of transformation, and what the encoder writes around the image data. It
> is Rust in Rattle's dialect, so it is proved free of undefined behaviour, and 3,000 streams under four
> transformations are compared with the crate `png` 0.18.1, with none different.
> **Proved:** what it calls to decide the pixels, in four libraries (the five filters, the header and every size, the
> expansion of samples, palettes and transparency, the merging of Adam7 passes, and zlib through Rattle's verified
> example), and CRC-32 from crc32fast-rattle. Damaged zlib streams fall back to miniz_oxide-rattle, which is partly
> proved.
> **Missing:** writing interlaced images, the `ALPHA` transformation, APNG, text and color chunks, and 16-to-8-bit
> conversion other than stripping. The [whole list](#what-is-missing) is below.

PNG is the lossless image format of the web. A PNG file is a list of chunks: a header with the size and the kind of
pixel, an optional palette and transparency, and the pixel rows, each row filtered against its neighbours and the
whole compressed with zlib. Rows may be sent in seven interlaced passes. This library reads every kind of PNG image
that the crate `png` reads, and writes them without interlacing. A filter that is off by one byte, a size that
overflows, a palette entry read past its end or a pass put in the wrong column gives a wrong image, or in C a read out
of bounds. Here those computations have contracts that are proved, and the code that uses them is proved never to read
or write out of bounds.

```rust
use png::{BitDepth, ColorType, Decoder, Encoder, Filter, Transformations};

fn main() {
    let pixels: Vec<u8> = (0..16 * 8 * 4).map(|i| (i * 7) as u8).collect();
    let mut file: Vec<u8> = Vec::new();
    let mut encoder = Encoder::new(&mut file, 16, 8);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_filter(Filter::Adaptive);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();

    let mut decoder = Decoder::new(file.as_slice());
    decoder.set_transformations(Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0u8; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert!(buf == pixels && info.width == 16);
}
```

That is a shorter form of [`example/src/main.rt`](example/src/main.rt), which every build compiles and proves, and the
quickstart runs.

| Claim | Status |
|:--|:--|
| Each of the five filters reconstructs a row as the PNG specification says, and undoes its own filtering | **Proved** (`png_filter`) |
| The header is read exactly, and the bytes of every row, pass and image are computed without overflow | **Proved** (`png_header`) |
| Samples of 1 to 16 bits, palettes and tRNS become pixels as the definitions say, and Adam7 passes land in their columns | **Proved** (`png_pixels`) |
| Every stream that the encoder writes decodes to its filtered rows, and every whole stream is decoded exactly | **Proved** (`png_zlib`, over Rattle's verified zlib) |
| Every chunk's CRC-32 | **Proved** in [crc32fast-rattle](https://github.com/jiayaoqijia/crc32fast-rattle/tree/4712b4990c027b1213c249c1908061274d2d80c1) |
| No program built here has undefined behaviour, whatever bytes it reads | **Proved** |
| The decoder gives what `png` 0.18.1 gives, and refuses what it refuses | **Tested**: 3,000 streams, a fifth of them damaged, under four transformations: 0 different |
| `png` reads back what this encoder writes | **Tested**: 1,237 images, all the same |
| The encoder emits the bytes that `png` emits | **No claim**: its zlib stream differs |
| Speed | **Measured**: see [Benchmarks](#benchmarks) |

## Features

- **Read** every color type (gray, RGB, indexed, gray with alpha, RGBA) at every bit depth that it allows (1, 2, 4, 8
  and 16), with PLTE and tRNS, interlaced or not, from any `Read`.
- **Transformations** `IDENTITY` (the samples as stored), `EXPAND` (8-bit gray, palette to RGB or RGBA, tRNS to
  alpha), `STRIP_16` and both together, as in `png` 0.18.1.
- **Write** every color type and bit depth, with a palette and tRNS, and the filters None, Sub, Up, Average, Paeth or
  `Adaptive`, which picks one per row as `png` does.
- **CRCs** checked on every chunk, or ignored with `ignore_checksums`. Damaged ancillary chunks are skipped, as `png`
  skips them.
- **Limits** on the bytes held for one image, checked before memory is taken.
- No `unsafe`, no axioms.

## Quickstart

You need x86-64 Linux with AVX2, gcc, Python 3, Git, Rust with Cargo, and
[Bazelisk](https://bazel.build/install/bazelisk), installed as `bazel`. Rattle has no package manager and no binary
release, so build its compiler from source first. That takes four to six hours, needs [rustup](https://rustup.rs) and
32 GiB of memory, and has to be done once. Rattle's
[README](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md#building-from-source)
says more.

```
# Rattle, at the commit that this repository is proved with
git clone https://github.com/anthropics/rattle.git
git -C rattle checkout 3237c1496
(cd rattle/antt && rustup target add x86_64-unknown-linux-musl)
(cd rattle/rattle && ./bootstrap.sh)
```

Then get this repository beside it, check every proof, and run the tests. Bazel fetches miniz_oxide-rattle at a fixed
commit, and Cargo fetches the crates of the comparison, at the versions of its lock file:

```bash
git clone https://github.com/jiayaoqijia/png-rattle.git
cd png-rattle
bazel build //...
bazel-bin/example/example

# Write the test streams and what png 0.18.1 reads from them, read them here, and read what this port wrote with png
mkdir -p build
cargo run --locked --release --manifest-path tests/oracle/Cargo.toml >build/fixtures
bazel-bin/tests/vector_test/vector_test build/fixtures build/written
cargo run --locked --release --manifest-path tests/oracle/Cargo.toml -- check <build/written
```

The first build also checks the proofs of Rattle's standard library and of its zlib, which took about an hour on 8
cores. This repository's own proofs take a few minutes more.

### In your own project

Add this to your `MODULE.bazel`, with the real paths:

```starlark
bazel_dep(name = "rattle")
local_path_override(module_name = "rattle", path = "../rattle/rattle")

bazel_dep(name = "png_rattle")
local_path_override(module_name = "png_rattle", path = "../png-rattle")
```

Then put `"@png_rattle//png"` in a target's `deps`, beside `"@rattle//library/std"`, and the proved libraries, such as
`"@png_rattle//png_filter"`, if your code calls them.

## Formal verification

`bazel build` checks the proof of every contract, and makes no executable if one fails. The proved libraries rest on
definitions in their `specs` folders, which are plain arithmetic on natural numbers and lists. This is the core of the
filters, from [`png_filter/specs/Lib.antt`](png_filter/specs/Lib.antt):

```
-- Section 9.4. With p = a + b - c, the distances |p - a|, |p - b| and |p - c| are |b - c|, |a - c| and |a + b - 2c|.
-- Ties go to a, then to b.
paeth a b c =
    let pa = dist b c in
    let pb = dist a c in
    let pc = dist (a + b) (2 * c) in
    cond (leb pa pb && leb pa pc) a (cond (leb pb pc) b c)

-- The prediction of filter type 0 (None), 1 (Sub), 2 (Up), 3 (Average) and 4 (Paeth).
predict kind a b c =
    cond (leb kind 0) 0 (cond (leb kind 1) a (cond (leb kind 2) b (cond (leb kind 3) ((a + b) / 2) (paeth a b c))))

-- The first n reconstructed bytes: each is the raw byte plus the prediction from bytes already reconstructed.
recon kind bpp above raw (suc n) =
    recon kind bpp above raw n
      ++ [ (at raw n + predict kind (left bpp (recon kind bpp above raw n) n) (at above n) (left bpp above n)) % 256 ]
```

`unfilter` in [`png_filter/src/lib.rt`](png_filter/src/lib.rt) reconstructs the row in place, and its contract says
that the result is `recon … (length row)`. `filter` is defined the same way, and the lemma `round_trip` proves that
reconstructing a filtered row gives the row back, for every filter type and every row of bytes.

```mermaid
flowchart LR
    src["<b>png_*/src</b><br/>code with contracts"] --> rattle["<b>rattle</b><br/>the compiler"]
    specs["<b>png_*/specs</b><br/>PNG arithmetic"] --> rattle
    stream["<b>png/src</b><br/>chunk code, Rust dialect"] --> rattle
    rattle --> goals["proof goals"]
    goals --> antt{"<b>AnTT</b><br/>the proof checker"}
    proofs["<b>png_*/proofs</b><br/>answers to the goals"] --> antt
    antt -- "each goal is proved" --> exe["x86-64 executable"]
    antt -- "a goal is open" --> stop["no executable"]
    classDef good fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    classDef bad fill:#ffe3e3,stroke:#c92a2a,color:#1b1b1b
    class exe good
    class stop bad
```

### What is proved

| Library | Function | Contract |
|:--|:--|:--|
| [`png_filter`](png_filter/src/lib.rt) | `unfilter(kind, bpp, above, row)` | `true` exactly for filter types 0 to 4, `bpp ≥ 1` and an upper row of the same length, and then the row becomes `unfilter kind bpp above row`. Otherwise it is unchanged |
| | `filter(kind, bpp, above, row)` | `Some (filter kind bpp above row)` under the same conditions, else `None`. `unfilter` undoes it (`round_trip`) |
| | `paeth(a, b, c)`, `predict(kind, a, b, c)` | The definitions above |
| [`png_header`](png_header/src/lib.rt) | `header(data)` | The width, height, depth, color type and interlace flag, exactly when the chunk is 13 bytes and every field is allowed |
| | `be32`, `be32_bytes`, `channels`, `valid`, `bits_per_pixel`, `filter_bpp` | Big-endian words both ways, and the facts of each color type |
| | `line_bytes`, `pass_width`, `pass_height`, `pass_bytes`, `data_bytes` | The bytes of a row, the size of each Adam7 pass, and the filtered bytes of the whole image, below 2⁹⁶ |
| [`png_pixels`](png_pixels/src/lib.rt) | `unpack(row, depth, count)` | The first `count` samples of 1, 2, 4 or 8 bits, one to a byte, or `None` if the row is too short |
| | `expand_gray`, `expand_indexed` | Gray scaled to 8 bits, palette entries as RGB or RGBA with tRNS alpha, opaque black past the palette |
| | `expand_keyed`, `strip16` | A tRNS color key as an alpha channel at 8 or 16 bits, and the high byte of each 16-bit sample |
| | `merge(old, line, size, x0, dx, width)` | The row with the pixels of one pass at `x0`, `x0 + dx`, … taken from `line` |
| [`png_zlib`](png_zlib/src/lib.rt) | `compress(data, level)` | A stream that the reference zlib decoder of Rattle's example decodes to `data` |
| | `decompress(stream, out)` | `Ok n` with exactly the reference decoder's output, or which way it fails |
| [`crc32fast`](crc32fast) | `Hasher`, `hash` | CRC-32 as its specification defines it, from crc32fast-rattle |

Every program that Bazel builds here, which are the example, the test and the benchmark, is proved to have no undefined
behaviour, with `png` and every library below it: no read or write out of bounds, and no use of freed or uninitialised
memory. [SOUNDNESS.md](SOUNDNESS.md) says exactly what that covers.

### What is only tested

`png/src` is Rust in Rattle's dialect, with no contracts. A panic there aborts the program, and none happened in any
test. Which chunks the decoder accepts, skips or refuses, how IDAT chunks are joined, the order of rows and passes,
which transformation applies, how `Limits` is charged and what the encoder writes around the image data are tested
only. So is the fallback for damaged zlib streams, through miniz_oxide-rattle, whose own stream code is tested in the
same way.

### What the proofs rest on

- **The definitions** in each library's `specs`, and the PNG specification as they read it.
- **The contracts.** A proof shows that the code does what they say, not that they say what you want.
- **AnTT**, which checks the proofs, **Rattle's front end** and its Rust dialect, which turn the source into the form
  that the proofs are about, the **machine model** of x86-64 and Linux, and **the build**: Rattle's executable, Bazel
  and its caches. [SOUNDNESS.md](SOUNDNESS.md) has the details.

## What it took

Lines, without comments and blank ones:

| Part | Code | Contracts | Specification | Proofs |
|:--|--:|--:|--:|--:|
| `png_filter` | 64 | 7 | 39 | 206 |
| `png_header` | 126 | 22 | 50 | 16 |
| `png_pixels` | 154 | 34 | 51 | 184 |
| `png_zlib` | 16 | 8 | | 3 |
| `crc32fast`, from crc32fast-rattle | 567 | 22 | 30 | 553 |
| `png`, in Rust's dialect | 689 | | | |

Most goals fell to the default tactic. The filters took the most: the specification reconstructs a row from the left,
so the loop's invariant says that the bytes before `i` are `recon … i` and those after are still raw, and the round
trip needed an induction over the row that keeps the bytes to the left of each position in step. The sizes needed two
small lemmas, that a 32-bit count of rows times a 64-bit row stays below 2⁹⁶.

## Design

```mermaid
flowchart TD
    subgraph read["Reader::next_frame"]
        r1["chunks: IHDR, PLTE, tRNS, IDAT; CRC from crc32fast"] --> r2["png_header::header, data_bytes"]
        r2 --> r3["png_zlib::decompress, or miniz_oxide-rattle if the stream is damaged"]
        r3 --> r4["png_filter::unfilter, row after row, pass after pass"]
        r4 --> r5["png_pixels: expand, key, strip"]
        r5 --> r6["png_pixels::merge, if interlaced"]
    end
    subgraph write["Writer::write_image_data"]
        w1["png_header: sizes"] --> w2["png_filter::filter, adaptive choice"]
        w2 --> w3["png_zlib::compress"]
        w3 --> w4["IDAT chunks of up to 1 MiB, CRC from crc32fast"]
    end
```

The decoder reads chunks until the first IDAT, then joins every IDAT into one buffer, charged to `Limits` before it
grows, and inflates exactly the bytes that the header asks for. A whole and valid zlib stream goes through the verified
decoder. One that it refuses, because it is cut short after the image data, has a wrong Adler-32 or more data than the
image, goes to the streaming decoder of miniz_oxide-rattle, which stops after the image's bytes as `png` does. Each row
is reconstructed in place and then transformed. An interlaced image is reconstructed pass by pass, and each pass's
rows are merged into the output.

## API

| Item | What it does |
|:--|:--|
| `Decoder::new(r)`, `new_with_limits(r, limits)` | A decoder over any `Read` |
| `set_transformations(t)`, `set_limits(l)`, `ignore_checksums(b)` | Settings, before `read_info` |
| `read_info()` | Reads up to the image data, and gives a `Reader` |
| `Reader::info()`, `output_color_type()`, `output_buffer_size()`, `output_line_size(w)` | The header, palette and tRNS, and the output's shape |
| `next_frame(&mut buf)` | Decodes the image into `buf`, and gives an `OutputInfo` |
| `finish()` | Reads the chunks after the image data, up to IEND |
| `Encoder::new(w, width, height)` | An encoder over any `Write` |
| `set_color`, `set_depth`, `set_palette`, `set_trns`, `set_filter` | Settings, before `write_header` |
| `write_header()`, `Writer::write_image_data(data)`, `write_chunk(kind, data)`, `finish()` | The header, the image, any other chunk, and IEND |
| `ColorType`, `BitDepth`, `Transformations`, `Filter`, `Info`, `OutputInfo`, `Limits` | As in `png` 0.18.1 |
| `DecodingError`, `EncodingError` | `IoError`, `Format`, `Parameter`, `LimitsExceeded` |

### What is missing

- Writing interlaced images, and streaming writers that take a row at a time.
- The `ALPHA` transformation, 16-to-8-bit conversion other than `STRIP_16`, and gamma, sRGB, ICC and sBIT handling.
- APNG, text chunks, and the other ancillary chunks, which the decoder skips.
- A choice of compression level. The encoder always uses level 6 of Rattle's zlib.
- Proofs of the chunk code in `png/src`, and of the whole fallback decoder.

### How it differs

The API is a subset of that of `png` 0.18.1, with the same names. The encoder's zlib stream differs from the crate's, so
files differ byte by byte, but `png` reads every one of them back to the same pixels. The decoder accepts and refuses
the same streams as `png` 0.18.1 in every test. It checks the length of a PLTE chunk as the PNG standard asks; the
tests write no chunk of a wrong length.

## Other PNG ports to Rattle

Two other ports took on PNG before this one, and are worth a look:

- [jimmychung28/rattle-png](https://github.com/jimmychung28/rattle-png/tree/3ff2cec35bd445b5ffcc08521783c53b00a3cb9e)
  is a fully proved decoder of 8-bit images to PAM, over Rattle's zlib example.
- [image-rt/rattle-png](https://github.com/image-rt/rattle-png/tree/5345392c2f5f533b90eff54e759ebbc962b06074) reads
  and writes RGB and RGBA at 8 bits without interlacing, with the filters proved reversible, also over Rattle's zlib.

This one covers more of the crate: every bit depth from 1 to 16, palettes and transparency, Adam7, the crate's
transformations and its API, and a comparison with the crate itself.

## Use it with an AI model

[`skills/png-rattle`](skills/png-rattle/SKILL.md) is a skill for Claude Code and other tools that read
[Agent Skills](https://agentskills.io). It tells the model how to add the library to a project, what each function
promises, and what a proof can build on. In Claude Code:

```
/plugin marketplace add jiayaoqijia/png-rattle
/plugin install png-rattle@png-rattle
```

Or copy the folder into your tool's folder of skills:

```bash
cp -r skills/png-rattle ~/.claude/skills/
```

Then ask for what you need, for example:

> Save each frame of this simulation as a grayscale PNG, and read one back to check it.

Rattle's own [two skills](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/skills)
help with the language and its proofs, so install them too.

## Layout

```
png/                the decoder and the encoder, in Rust's dialect
png_filter/         the five filters: src, specs, proofs
png_header/         IHDR, sizes and Adam7 passes
png_pixels/         samples, palettes, transparency and the merging of passes
png_zlib/           zlib, over Rattle's verified example
crc32fast/          CRC-32, from crc32fast-rattle
example/            the program above
tests/oracle/       writes the test streams, and reads them and this port's with png 0.18.1
tests/vector_test/  reads them here and writes them again
bench/              the benchmark, and bench/rust for the crate
evidence/           the planted bugs
```

## Tests

The [oracle](tests/oracle/src/main.rs) builds 3,000 streams by hand: 15 pairs of color type and bit depth, random sizes
up to 70 × 40, random filter types, Adam7, palettes of random length, tRNS chunks up to one entry longer than the
palette, tEXt chunks, and zlib at levels 0 to 9 from the crate `miniz_oxide`, split into up to three IDAT chunks. Every
fifth stream is damaged: a flipped bit, a cut, or a broken zlib stream with a correct CRC. It decodes each with `png`
0.18.1 under four transformations (`IDENTITY`, `EXPAND`, `STRIP_16` and both). The [vector
test](tests/vector_test/src/main.rs) runs 160 filter round trips, decodes every stream under the same transformations
through a reader that hands over 1, 7 or 4,096 bytes at a time, and compares the pixels, the output color type and the
depth, or that both refuse. It then writes every image that `png` decoded without interlacing again, with each filter in
turn, and the oracle reads those back with `png`. On Linux, from a fresh clone:

```
160 filter round trips; 3000 streams under 4 transformations: 10268 decoded as png 0.18.1 decodes them, 1732 refused by both, 0 different; 1237 written again
png 0.18.1 read 1237 streams that the port wrote: 1237 the same, 0 different
```

### Planted bugs

31 bugs were planted in the proved parts, one build each, with at least one in every function of `png_filter`,
`png_header`, `png_pixels` and `png_zlib`. The build refused 29, each with an open goal or a proof that fails over a
value; no log says `has no field`. The other two change nothing: a Paeth tie between `a` and `b` with `pa ≤ pc`
happens only when `a = b`, and 8 bits give a `bpp` of 1 in both branches. A harmless twin, the same code spelled
another way, was accepted, and the originals build again. Each bug and its refusal is in
[evidence/planted-bugs.tsv](evidence/planted-bugs.tsv).

## Benchmarks

Time for a 512 × 512 RGBA image of smooth gradients with a little noise, with the adaptive filter, and the lower the
better. `Rust` is `png` 0.18.1 at its default compression, compiled by rustc 1.97 with LTO. Rattle always assumes a
processor with AVX2, and the last column lets rustc assume it too.

| Call | This crate | Rust | Rust with AVX2 |
|:--|--:|--:|--:|
| `write_image_data` and `finish` | **53.7 ms** | 158 ms | 197 ms |
| bytes written | **242,215** | 242,848 | 242,848 |
| `next_frame`, own stream | 5.32 ms | **4.03 ms** | 3.88 ms |
| `next_frame`, the stream of `png` | 4.65 ms | | |

These are the best of 15 runs, on a shared cloud machine (Intel Xeon at 2.20 GHz) that was busy with other builds, so
the numbers are rough. Reading is about a third slower than Rust. Of its 5.3 ms, the verified zlib decoder takes 1.7
ms and the proved `unfilter`, which works a byte at a time, 4.8 ms, so that is where to look first. Writing is three
times faster than the crate at its default level, with a slightly smaller stream: the faster algorithm of Rattle's zlib
example at level 6 does well on this image, and the crate spends more effort. `bazel-bin/bench/bench` and `cargo run
--release` in `bench/rust` run the two programs, and `PNG_BENCH_PARTS=1` times the parts of a read.

## FAQ

### Is the whole decoder proved?

No. The filters, the sizes, the pixel arithmetic, zlib for whole streams and CRC-32 are proved, and the rest is proved
free of undefined behaviour and tested. A stream that makes the decoder return wrong pixels without breaking memory
safety is possible in principle, and only the tests speak against it.

### Is it ready for production?

No. See the warning at the top, and [SECURITY.md](SECURITY.md).

### Can I use it from Rust or C?

Not directly. Rattle builds Rattle programs, and `png/src` is Rust only in Rattle's dialect. A Rust program can keep
using `png`.

### How much memory does it need?

The compressed data of the image, its filtered rows, and the output, plus one pass at a time for an interlaced image.
`Limits` bounds those bytes, 64 MiB by default.

### Why is there no CI badge?

Checking the proofs needs a large Linux machine, so there is no CI. The quickstart is what a reviewer runs.

## Security

Please report security problems privately, as [SECURITY.md](SECURITY.md) says, and not in a public issue. RustSec lists
no advisory for `png`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License and credits

GPL-3.0-only, see [LICENSE](LICENSE). The crate `png` is by nwin and the image-rs developers, under MIT or Apache 2.0.
[THIRD_PARTY.md](THIRD_PARTY.md) lists what this port follows from it, and the PNG specification. CRC-32 comes from
crc32fast-rattle and the fallback decoder from miniz_oxide-rattle, both under GPL-3.0-only. Rattle and its zlib
example are by Anthropic.
