# Molasses

Molasses encourages regular breaks by gradually slowing keyboard and pointer input when a break is overdue. See [docs/REQUIREMENTS.md](docs/REQUIREMENTS.md), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and [docs/ROADMAP.md](docs/ROADMAP.md).

## Building
Install [rustup](https://rustup.rs). The toolchain version is pinned in `rust-toolchain.toml` and is installed on first use.

On Linux, install the Slint system dependencies first:

```sh
sudo apt-get install libfontconfig1-dev libxkbcommon-dev
```

| Task | Command |
|---|---|
| Build | `cargo build --release` |
| Run | `cargo run -p molasses` |
| Test | `cargo test` |
| Format check | `cargo fmt --check` |
| Lint | `cargo clippy --all-targets -- -D warnings` |
| License, advisory, and network-crate checks | `cargo deny check` (requires `cargo install --locked cargo-deny`) |

Pushing a tag that starts with `v` builds Windows x86_64, macOS aarch64, and macOS x86_64 binaries and attaches them to a GitHub Release.

## License
Molasses is licensed under the [MIT License](LICENSE).

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg)](https://slint.dev)

The user interface is built with [Slint](https://slint.dev), used under the Slint Royalty-free License 2.0.
