---
name: png-rattle
description: "Use png-rattle, a PNG decoder and encoder for Rattle. Use when Rattle code (.rt or .rs files) reads or writes PNG images, when porting Rust code that uses the `png` crate, or when a proof needs PNG filters, header sizes, Adam7 passes, sample expansion or zlib."
license: GPL-3.0-only
---

# png-rattle

Reads PNG images of every color type and bit depth, with palettes, tRNS transparency and Adam7 interlacing, and writes
them without interlacing. The names follow the Rust crate `png` 0.18. What decides the pixels is proved in four small
libraries: the five filters, the header's fields and sizes, the expansion of samples and the merging of passes, and
zlib through Rattle's verified example. The chunk code in `png` is Rust in Rattle's dialect: proved free of undefined
behaviour, and tested against the crate `png` 0.18.1, but without a contract that says what it reads or writes.

## Set up

Rattle builds on x86-64 Linux only. On another system, work in a Linux machine that has a built checkout of
[Rattle](https://github.com/anthropics/rattle). This library is proved with Rattle's commit `3237c1496`.

1. Look for a checkout of `png-rattle`. If there is none, clone `https://github.com/jiayaoqijia/png-rattle.git` beside
   the project.
2. Add this to the project's `MODULE.bazel`, with the real paths. Every module has to use the same `rattle`. Bazel
   fetches `miniz_oxide-rattle`, the lenient fallback for damaged streams, by itself.

   ```starlark
   bazel_dep(name = "rattle")
   local_path_override(module_name = "rattle", path = "../rattle/rattle")

   bazel_dep(name = "png_rattle")
   local_path_override(module_name = "png_rattle", path = "../png-rattle")
   ```

3. Add `"@png_rattle//png"` to the `deps` of the target in `BUILD.bazel`, beside `"@rattle//library/std"`. Add
   `"@png_rattle//png_filter"` and the others too if your code calls them.

## Call it

[`example/src/main.rt`](../../example/src/main.rt) is a whole program that every build compiles and checks:

```rust
use png::{BitDepth, ColorType, Decoder, Encoder, Filter, Transformations};

let mut file: Vec<u8> = Vec::new();
let mut encoder = Encoder::new(&mut file, 16, 8);
encoder.set_color(ColorType::Rgba);
encoder.set_depth(BitDepth::Eight);
encoder.set_filter(Filter::Adaptive);
let mut writer = encoder.write_header()?;
writer.write_image_data(&pixels)?;        // rows one after the other, 16 * 4 bytes each
writer.finish()?;

let mut decoder = Decoder::new(file.as_slice());
decoder.set_transformations(Transformations::EXPAND);
let mut reader = decoder.read_info()?;
let mut buf = vec![0u8; reader.output_buffer_size().unwrap()];
let info = reader.next_frame(&mut buf)?;  // info.color_type, info.bit_depth, info.line_size
reader.finish()?;
```

- **The default transformation is `IDENTITY`**, as in the crate: samples come out as the file holds them, packed below
  8 bits and big-endian at 16. `EXPAND` gives 8-bit gray, palette colors as RGB or RGBA, and tRNS as an alpha channel.
  `STRIP_16` keeps the high byte. `normalize_to_color8()` is both. `ALPHA` is not supported.
- **Interlaced images come out whole**, with the seven passes merged. The writer writes no interlaced images.
- **`Limits`** caps the bytes that the decoder holds for one image, 64 MiB by default.
- **`set_palette`, `set_trns`** on the encoder write PLTE and tRNS. Indexed images need a palette.
- No APNG, no text chunks, no gamma or color management, no `Info` fields beyond the header, palette and tRNS.

## Prove with it

`png`'s own functions have no contracts, so a proof can't build on what they return. The proved libraries can be
called directly:

| Function | Contract, in terms of the library's `specs` |
|:--|:--|
| `png_filter::unfilter(kind, bpp, above, row)` | Gives `true` exactly for filter types 0 to 4, `bpp ≥ 1` and rows of one length, and then `row` becomes `unfilter kind bpp above row` |
| `png_filter::filter(kind, bpp, above, row)` | `Some (filter kind bpp above row)` under the same conditions; and `unfilter` undoes `filter` |
| `png_header::header(data)` | The IHDR fields, exactly when the chunk is 13 bytes and every field is allowed |
| `png_header::line_bytes`, `pass_width`, `pass_height`, `pass_bytes`, `data_bytes` | The sizes of rows, passes and the whole filtered image, without overflow |
| `png_pixels::unpack`, `expand_gray`, `expand_indexed`, `expand_keyed`, `strip16` | Samples below 8 bits, gray scaled to 8 bits, palette lookups, tRNS keys as alpha, high bytes |
| `png_pixels::merge(old, line, size, x0, dx, width)` | The row with one Adam7 pass's pixels put in place |
| `png_zlib::compress(data, level)` | A stream that the reference zlib decoder decodes to `data` |
| `png_zlib::decompress(stream, out)` | `Ok n` exactly with the reference decoder's output, or why not |

## Check your work

- `bazel run //PACKAGE:NAME.dev` lists open goals in seconds to minutes, but gives no verdict. Only `bazel build` with
  exit status 0 does.
- The first build also checks Rattle's standard library and its zlib, which takes an hour or more on 8 cores.
- If a goal stays open, strengthen an invariant or add a lemma. Don't weaken a contract, and don't use `unproved`,
  `proved = False` or an axiom, because then the proof says nothing.
- Rattle's own `rattle` and `antt` skills explain contracts, invariants and tactics.

## License

The library is under GPL-3.0. Tell the user if their project isn't under a compatible license, because a program that
contains the library can then not be distributed.
