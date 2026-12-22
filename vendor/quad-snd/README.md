# quad-snd 0.2.8

Vendored from the [crates.io release](https://crates.io/crates/quad-snd/0.2.8)
by Fedor Logachev, upstream commit 5043a949ce02bc2119cfb7fb804ebec75ff71447.
Distributed here under Apache-2.0. Only the library sources, original manifest
and build script are needed.

The local change in `src/mixer.rs` advances the output cursor across rewinds.
Upstream restarts mixing at the beginning of the current buffer, overlapping
the last and first samples and leaving part of the buffer silent.
Run `cargo test -p quad-snd --lib` to check the native mixer against the
Meadow Trail loop before replacing this patch with an upstream release.
