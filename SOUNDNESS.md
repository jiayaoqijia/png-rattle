# What the proofs show

Rattle checks a proof about each program that it builds. This page says what the proofs here claim, what they rest on
and what they leave open. Rattle's own [threat
model](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md)
has the details.

## What is proved

**The five filters are exact, and each undoes its inverse.** `png_filter::unfilter` reconstructs a row exactly as
section 7.3 of the PNG specification says, byte after byte from the left, with `paeth` breaking ties toward the left
byte and then the byte above. `png_filter::filter` gives the filtered row. Both accept exactly the filter types 0 to 4,
at least one byte per pixel and an upper row of the same length. A lemma, `round_trip` in
[`png_filter/specs/Lemmas.antt`](png_filter/specs/Lemmas.antt), proves that reconstructing a filtered row gives the
row back for every filter type, and the example's `filtered_back` carries that to the code.

**The header and the sizes are exact.** `png_header::header` reads the 13 bytes of IHDR and accepts exactly the
combinations of color type and bit depth that the specification allows, a width and a height above 0, and the
compression, filter and interlace methods that exist. Like `png` 0.18.1, it doesn't
refuse sizes above 2³¹ - 1. The bytes of a row, of each Adam7 pass and of the whole filtered
image are computed without overflow, in 128 bits where 64 might not hold them.

**Samples become pixels as the definitions say.** `png_pixels` unpacks samples of 1, 2, 4 and 8 bits, scales gray to
8 bits, looks up palette entries with their tRNS alpha (opaque black past the end of the palette, as `png` gives),
turns a tRNS color key into an alpha channel at 8 and 16 bits, keeps the high byte of 16-bit samples, and puts the
pixels of one Adam7 pass in their places in a row. Each function gives `None` exactly when its input is too short.

**CRC-32 is proved in [crc32fast-rattle](https://github.com/jiayaoqijia/crc32fast-rattle/tree/4712b4990c027b1213c249c1908061274d2d80c1)**,
whose library is copied in `crc32fast`. Every chunk's CRC is computed and checked with it.

**zlib is proved in Rattle's example.** `png_zlib::compress` gives a stream that the reference decoder of RFC 1950
and 1951 decodes to its input, and `png_zlib::decompress` gives exactly what that decoder gives. Every image that the
encoder writes goes through `compress`, and every whole and valid stream that the decoder reads goes through
`decompress`.

**Every program that Bazel builds here has no undefined behaviour, whatever its input.** Those are the ones in
`example`, `tests/vector_test` and `bench`. None reads or writes out of bounds, or uses freed or uninitialised memory.

- The proof covers a program with every crate below it: `png`, the proved libraries, Rattle's zlib, miniz_oxide-rattle
  and Rattle's standard library.
- It reaches down to the x86-64 executable.
- No crate here has `unsafe` code, calls foreign code, sets `proved = False`, lists modules as `unproved` or adds an
  axiom.

A program of yours that uses the library needs its own build, and gets its own proof.

## What is not proved

| Question | What there is instead |
|:--|:--|
| Does the decoder give the pixels that the file holds? | The parts above are proved. Which chunks are read, skipped or refused, the order of rows and passes, and which transformation applies, are Rust in Rattle's dialect with no contract. 3,000 streams from a generator of the oracle, under four transformations, are compared with `png` 0.18.1 |
| Does the decoder refuse what `png` refuses? | Tested on the same streams, a fifth of which are damaged: both refuse the same ones |
| Damaged and truncated zlib streams | A stream that the verified decoder can't read whole, such as one cut short after the image data, goes to the streaming decoder of miniz_oxide-rattle, which stops after the image's bytes as `png` does. That decoder is partly proved, and its stream code tested, as its own README says |
| Does the encoder write a file that holds its pixels? | Its zlib stream is proved to hold the filtered rows. The rest is tested: `png` 0.18.1 reads back all 1,237 images written in the tests |
| Does `png/src` ever panic? | Nothing proves that it doesn't. In the dialect a panic, such as an overflow, aborts the program, and that is safe. None happened in the tests |
| Is the decoder's memory bounded by `Limits`? | Tested only |
| Is it fast? | [Benchmarks](README.md#benchmarks), and nothing is proved |
| Can a program run out of memory or stack? | Nothing. Either one ends the program, and the theorem allows that |

## What the proofs rest on

- **The definitions** in `png_filter/specs`, `png_header/specs`, `png_pixels/specs`, those of crc32fast-rattle and
  Rattle's zlib, and the [PNG specification](https://www.w3.org/TR/png-3/) as they read it.
- **The contracts.** A proof shows that the code does what they say, not that they say what you want.
- **AnTT**, which checks the proofs. It is new.
- **Rattle's front end**, which turns the source into the form that the proofs are about, with the desugaring of the
  Rust dialect that `png/src` is written in. It isn't proved correct, and is known to compile some programs wrongly.
  Such a program still gets its proof, but of something other than what the source says. The tests run a program that
  was proved, so they would show a wrong result.
- **The definitions**: what that form means, the logic, and the contracts of the standard library.
- **The machine model**: an x86-64-v3 processor and Linux, as Rattle describes them.
- **The build**: Rattle's own executable, Bazel and its caches.

## Known problems

- Rattle is a research preview. Its authors list known holes, such as stale proof caches, and expect more.
- The proofs were checked with commit `3237c1496` of Rattle only, and on one kind of machine.

## Check it yourself

The [quickstart](README.md#quickstart) has the steps. Trust Bazel's exit status: `bazel build //...` ends with 0 only
if every proof was accepted. If any axiom was used, Rattle prints it and lists it in `NAME.verdict.axioms`. There
should be none.
