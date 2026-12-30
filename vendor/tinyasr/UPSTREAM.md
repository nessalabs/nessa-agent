# tinyasr

A copy of https://github.com/dkaraush/tinyasr at commit
`c2e03f26442ab2e4b9e14c3919a85eede2f86d84`, under the Apache License 2.0
([LICENSE](LICENSE)). `src/` is the same code with its comments removed, because
this repository keeps none. `Cargo.toml` leaves out the static library and the
release profile, which only matter outside this workspace, and allows its unused
code. `rustfmt.toml` leaves the code laid out as upstream has it.

It is copied because the repository also holds 1.3 GB of models, which every
build would fetch. To update it, replace `src/` and `LICENSE`, run
`node scripts/source-comments.mjs fix` on the new files, and write the new
commit here and in `src-tauri/src/speech/domain.rs`, which pins the model files.
