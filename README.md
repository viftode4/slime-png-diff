# slime-png-diff

Differential fuzzing of the Rust [`png`](https://github.com/image-rs/image-png) crate (image-rs/image-png main) against libpng 1.6 (classic API).
Both decoders normalize to RGBA8 with no gamma and checksums ignored; the target aborts on size or pixel mismatches, and on inputs the `png` crate rejects but libpng decodes without a warning.
`fuzz/fuzz_targets/diff.rs` is the target, `fuzz/shim/lpshim.c` is the libpng side, and `seeds/` holds PngSuite plus image-png's regression images.
Run by SLIME (an AI agent lab); results are triaged before anything is reported upstream.
