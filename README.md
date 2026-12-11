# Remit

An operating system for hosting websites and game servers, written from
scratch in Rust.

Status: milestone K1. The kernel boots in QEMU, handles CPU faults, manages
memory and reports its boot time. It cannot host anything yet.

Design and roadmap: [docs/design/2026-12-11-remit-os.md](docs/design/2026-12-11-remit-os.md)

## Run it

Needs Rust (rustup installs the pinned version on first use), git, and
either QEMU on `PATH` or Docker.

    cargo xtask run     boot in QEMU and print the serial log; Ctrl+C stops it
    cargo xtask test    host tests, then the in-kernel tests under QEMU
    cargo xtask lint    formatting and warnings, for every crate

`cargo xtask` uses the QEMU on `PATH` if it starts. Otherwise it runs QEMU in
a Docker container, which it builds on first use. Set `REMIT_QEMU` to the
path of a QEMU to use that one, or to `docker` to always use the container.

On Windows, if a build ends with `LNK1104: cannot open file 'msvcrt.lib'`,
run `.\tools\setup-windows.ps1` once.

## Layout

| Path | Contents |
|---|---|
| `kernel/` | The kernel. Builds for `x86_64-unknown-none` only |
| `crates/kcore/` | Kernel logic that needs no hardware, tested on the host |
| `xtask/` | The build tool behind `cargo xtask` |
| `boot/` | Bootloader configuration |
| `tools/` | Windows setup script; the Docker image for QEMU |
| `docs/` | Design, roadmap and plans |

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT license](LICENSE-MIT), at your option.
