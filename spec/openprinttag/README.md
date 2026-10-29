# Vendored OpenPrintTag specification data

Copied from <https://github.com/prusa3d/OpenPrintTag> (MIT licence, see `LICENSE`),
commit `060e420892d66c062c8af440c97701aab96bac79` (2026-10-09).

- `data/` – field and enum definitions; `crates/openprinttag/build.rs` generates the Rust tables from them.
- `tests/encode_decode`, `tests/specific/unknown_*` – tag dumps with the expected output of the
  reference tools, used by `crates/openprinttag/tests/vectors.rs`.

To update, copy the same files from a newer commit, change the hash above and run `cargo test`.
