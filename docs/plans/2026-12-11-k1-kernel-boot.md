# K1 Kernel Boot Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** Remit boots in QEMU, reports its boot time, handles CPU faults, manages memory, and tests itself with one command.

**Architecture:** A `no_std` Rust kernel that the Limine bootloader loads on a UEFI machine. Logic that needs no hardware lives in the `kcore` crate and is tested on the PC. Hardware code lives in the `kernel` crate and is tested by booting it in QEMU with tests compiled in. `cargo xtask` builds the boot disk folder and drives QEMU.

**Tech stack:** Rust 1.97.1 (stable), target `x86_64-unknown-none`. Limine v11.4.1, boot protocol base revision 6. Crates: `x86_64` 0.15.5, `spin` 0.12.3, `linked_list_allocator` 0.10.6. QEMU with its bundled edk2 UEFI firmware.

Design and roadmap: [docs/design/2026-12-11-remit-os.md](../design/2026-12-11-remit-os.md). This plan covers milestone K1 only.

## How this plan was checked

Every source and config file below was built with Rust 1.97.1 on 2026-12-11, and each task's failing and passing state was replayed in order, in a clean folder. The kernel states were booted in QEMU 10.0.13 inside a Linux container.

Not checked:

- **QEMU on this PC.** The installed QEMU 11.1.92 does not start (Prerequisite 2), so `cargo xtask run` and `cargo xtask test` were never run against a real QEMU on Windows. The code in `xtask` that starts QEMU and reads its output was run against a stand-in script.
- **The double-fault stack.** It is installed, and nothing triggers a double fault to prove it.

One replay out of three failed once in Task 2 with `error: failed to run custom build command for `rustversion``, and passed when repeated with no change. The cause was not found. If a build fails that way and names no line in this repository, run the command again before investigating.

Treat the plan as a hypothesis. Where a step's result differs from what is written, stop and find out why before going on.

## Global Constraints

- Rust stable 1.97.1, pinned in `rust-toolchain.toml`. No nightly features.
- The kernel builds for `x86_64-unknown-none` with zero warnings, both with and without `--features selftest`.
- No crates beyond `x86_64`, `spin` and `linked_list_allocator`. The Limine protocol structures are defined in `kernel/src/limine.rs`; the `limine` crate 0.6.5 needs nightly Rust.
- Tools depend on these exact serial lines: `remit: ready`, `selftest: all N passed`, `KERNEL PANIC:`.
- Run every command from the repository root, `C:\Development\Remit`.
- Do not run `cargo build --workspace`, `cargo test --workspace` or `cargo clippy --workspace`. The kernel cannot build for Windows. Plain `cargo build` and `cargo test` skip it.
- Run `cargo fmt --all` before each commit.
- One commit per task, with the message given in the task.

## Prerequisites on this PC

Both problems were found while checking this plan. Fix them before Task 1.

### 1. Rust cannot link Windows programs

Symptom: any `cargo build` or `cargo test` ends with `LINK : fatal error LNK1104: cannot open file 'msvcrt.lib'`.

Cause: Visual Studio 18 Professional is installed without the x64 C++ libraries, and Rust picks it over the Visual Studio 2022 Build Tools, which have them.

Fix, one of:

- **Permanent:** open Visual Studio Installer, choose Modify on Visual Studio 18 Professional, and add the workload "Desktop development with C++".
- **Per terminal:** work in "x64 Native Tools Command Prompt for VS 2022" from the Start menu.
- **Per command (this one was used to check the plan):** save the file below as `C:\Development\vs2022.cmd`, outside the repository, and prefix commands with it: `C:\Development\vs2022.cmd cargo xtask test`.

```bat
@echo off
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
%*
```

Check: Task 1, Step 5 passes. It is the first step that links a Windows program.

### 2. QEMU does not start

Symptom: `qemu-system-x86_64.exe` prints nothing and never exits. It is waiting behind an error dialog that reads "Failed loading SDL3 library."

Cause: QEMU 11.1.92 from winget ships an `SDL2.dll` that needs `SDL3.dll`, and `SDL3.dll` is missing from `C:\Program Files\qemu`.

Fix (not tested): copy the x64 `SDL3.dll` from an official SDL 3 release (<https://github.com/libsdl-org/SDL/releases>, file `SDL3-<version>-win32-x64.zip`) into `C:\Program Files\qemu`. Installing a different QEMU build that starts also works.

Check: this prints a version line within a few seconds.

```powershell
& "C:\Program Files\qemu\qemu-system-x86_64.exe" --version
```

### 3. Network access

The first `cargo xtask` run downloads crates and clones the Limine binaries from GitHub.

## File map

| File | Responsibility |
|---|---|
| `Cargo.toml` | Workspace: lists the three crates; keeps the kernel out of host builds |
| `rust-toolchain.toml` | Pins Rust 1.97.1 and the bare-metal target |
| `.cargo/config.toml` | The `cargo xtask` alias; kernel link settings |
| `boot/limine.conf` | Tells Limine which kernel to load |
| `crates/kcore/src/frames.rs` | Physical frame allocator (bitmap). No hardware access |
| `crates/kcore/src/time.rs` | Tick-to-time arithmetic. No hardware access |
| `kernel/build.rs`, `kernel/linker.ld` | Where the kernel image's sections go in memory |
| `kernel/src/main.rs` | Entry point: init order, panic handler |
| `kernel/src/limine.rs` | Limine boot protocol structures and requests |
| `kernel/src/serial.rs` | Serial port driver; `kprint!` and `kprintln!` |
| `kernel/src/qemu.rs` | Ends a QEMU test run with pass or fail |
| `kernel/src/cpu/mod.rs` | CPU init order; `halt` |
| `kernel/src/cpu/gdt.rs` | Segment table and task state segment |
| `kernel/src/cpu/idt.rs` | Interrupt table, exception stubs, exception handler |
| `kernel/src/mem.rs` | Frame allocator wiring, page mapping, heap |
| `kernel/src/time.rs` | Boot clock from the CPU timestamp counter |
| `kernel/src/selftest.rs` | In-kernel test list and runner |
| `xtask/src/main.rs` | `cargo xtask build`, `run`, `test` |

---

### Task 1: Workspace and physical frame allocator

RAM is handed out in 4 KiB pieces called frames. This task builds the allocator that tracks which frames are free, as plain Rust that runs and is tested on the PC. The kernel starts using it in Task 5.

**Files:**
- Create: `Cargo.toml`
- Create: `rust-toolchain.toml`
- Create: `.gitignore`
- Create: `crates/kcore/Cargo.toml`
- Create: `crates/kcore/src/lib.rs`
- Create: `crates/kcore/src/frames.rs` (tests are in the same file)

**Interfaces:**
- Consumes: nothing.
- Produces, in `kcore::frames`:
  - `pub const FRAME_SIZE: u64 = 4096`
  - `pub struct FrameAllocator<'a>`
  - `FrameAllocator::words_for(max_addr: u64) -> usize`
  - `FrameAllocator::new(bitmap: &'a mut [u64], max_addr: u64) -> Self` (every frame starts in use)
  - `release_region(&mut self, base: u64, len: u64)`
  - `reserve_region(&mut self, base: u64, len: u64)`
  - `alloc(&mut self) -> Option<u64>` (physical address)
  - `free(&mut self, addr: u64)`
  - `free_frames(&self) -> usize`

- [ ] **Step 1: Create the repository and workspace files**

```powershell
git init -b main
```

`Cargo.toml`:

```toml
[workspace]
resolver = "3"
members = ["crates/kcore"]

[workspace.package]
version = "0.1.0"
edition = "2024"
```

`rust-toolchain.toml`:

```toml
[toolchain]
channel = "1.97.1"
targets = ["x86_64-unknown-none"]
components = ["rustfmt", "clippy"]
```

`.gitignore`:

```text
/target
```

`crates/kcore/Cargo.toml`:

```toml
[package]
name = "kcore"
version.workspace = true
edition.workspace = true
```

`crates/kcore/src/lib.rs`:

```rust
//! Kernel logic that does not touch hardware, so it can be tested on the host
//! with `cargo test -p kcore`.

#![cfg_attr(not(test), no_std)]

pub mod frames;
```

- [ ] **Step 2: Write the failing tests**

`crates/kcore/src/frames.rs`, tests only for now:

```rust
//! Physical frame allocator: one bit per 4 KiB frame, set means in use.
//!
//! The allocator owns no memory. The caller hands it a bitmap, which lets the
//! same code run in the kernel (bitmap in physical RAM) and in host tests
//! (bitmap on the stack).

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    #[test]
    fn words_for_rounds_up() {
        assert_eq!(FrameAllocator::words_for(0), 0);
        assert_eq!(FrameAllocator::words_for(1), 1);
        assert_eq!(FrameAllocator::words_for(64 * FRAME_SIZE), 1);
        assert_eq!(FrameAllocator::words_for(64 * FRAME_SIZE + 1), 2);
    }

    #[test]
    fn new_allocator_has_nothing_to_give() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        assert_eq!(frames.free_frames(), 0);
        assert_eq!(frames.alloc(), None);
    }

    #[test]
    fn release_region_only_frees_whole_frames() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        // 0x1800..0x4800 fully contains frames 0x2000 and 0x3000 only.
        frames.release_region(0x1800, 0x3000);
        assert_eq!(frames.free_frames(), 2);
        let mut got = [frames.alloc().unwrap(), frames.alloc().unwrap()];
        got.sort();
        assert_eq!(got, [0x2000, 0x3000]);
        assert_eq!(frames.alloc(), None);
    }

    #[test]
    fn freed_frame_is_handed_out_again() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        frames.release_region(0x10000, 2 * FRAME_SIZE);
        let a = frames.alloc().unwrap();
        let _b = frames.alloc().unwrap();
        assert_eq!(frames.alloc(), None);
        frames.free(a);
        assert_eq!(frames.free_frames(), 1);
        assert_eq!(frames.alloc(), Some(a));
    }

    #[test]
    fn reserve_region_covers_partial_frames() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        frames.release_region(0, 8 * FRAME_SIZE);
        // 0x1800..0x2800 touches frames 0x1000 and 0x2000.
        frames.reserve_region(0x1800, 0x1000);
        assert_eq!(frames.free_frames(), 6);
        for _ in 0..6 {
            let addr = frames.alloc().unwrap();
            assert!(addr != 0x1000 && addr != 0x2000);
        }
    }

    #[test]
    fn never_hands_out_frames_past_max_addr() {
        // 10 frames tracked in a 64-bit word: bits 10..64 must stay in use.
        let mut bitmap = [0u64; 1];
        let mut frames = FrameAllocator::new(&mut bitmap, 10 * FRAME_SIZE);
        frames.release_region(0, 100 * FRAME_SIZE);
        assert_eq!(frames.free_frames(), 10);
        for _ in 0..10 {
            assert!(frames.alloc().unwrap() < 10 * FRAME_SIZE);
        }
        assert_eq!(frames.alloc(), None);
    }

    #[test]
    #[should_panic(expected = "is not allocated")]
    fn freeing_a_free_frame_panics() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        frames.release_region(0, MIB);
        frames.free(0x5000);
    }
}
```

- [ ] **Step 3: Run them, confirm they fail**

```powershell
cargo test --package kcore
```

Expect: FAIL to compile, with ``error[E0433]: cannot find type `FrameAllocator` in this scope`` and ``error[E0425]: cannot find value `FRAME_SIZE` in this scope``.

If it fails with `LNK1104: cannot open file 'msvcrt.lib'`, Prerequisite 1 is not fixed.

- [ ] **Step 4: Implement the allocator**

Replace `crates/kcore/src/frames.rs` with the full file (implementation above the same tests):

```rust
//! Physical frame allocator: one bit per 4 KiB frame, set means in use.
//!
//! The allocator owns no memory. The caller hands it a bitmap, which lets the
//! same code run in the kernel (bitmap in physical RAM) and in host tests
//! (bitmap on the stack).

pub const FRAME_SIZE: u64 = 4096;

pub struct FrameAllocator<'a> {
    bitmap: &'a mut [u64],
    frames: usize,
    free: usize,
    hint: usize,
}

impl<'a> FrameAllocator<'a> {
    /// Number of `u64` words needed to track every frame below `max_addr`.
    pub fn words_for(max_addr: u64) -> usize {
        (max_addr.div_ceil(FRAME_SIZE) as usize).div_ceil(64)
    }

    /// Covers physical addresses `0..max_addr`. Every frame starts in use;
    /// call [`Self::release_region`] for each usable region.
    pub fn new(bitmap: &'a mut [u64], max_addr: u64) -> Self {
        let frames = max_addr.div_ceil(FRAME_SIZE) as usize;
        assert!(bitmap.len() * 64 >= frames, "frame bitmap is too small");
        bitmap.fill(u64::MAX);
        Self {
            bitmap,
            frames,
            free: 0,
            hint: 0,
        }
    }

    /// Marks every whole frame inside `base..base + len` as free.
    /// A frame only partly inside the region stays in use.
    pub fn release_region(&mut self, base: u64, len: u64) {
        let first = base.div_ceil(FRAME_SIZE) as usize;
        let end = (((base + len) / FRAME_SIZE) as usize).min(self.frames);
        for frame in first..end {
            if self.is_used(frame) {
                self.clear(frame);
                self.free += 1;
            }
        }
    }

    /// Marks every frame that touches `base..base + len` as in use.
    pub fn reserve_region(&mut self, base: u64, len: u64) {
        let first = (base / FRAME_SIZE) as usize;
        let end = ((base + len).div_ceil(FRAME_SIZE) as usize).min(self.frames);
        for frame in first..end {
            if !self.is_used(frame) {
                self.set(frame);
                self.free -= 1;
            }
        }
    }

    /// Returns the physical address of a free frame and marks it in use.
    pub fn alloc(&mut self) -> Option<u64> {
        let words = self.bitmap.len();
        let start = self.hint / 64;
        for i in 0..words {
            let word = (start + i) % words;
            if self.bitmap[word] != u64::MAX {
                // Bits past `self.frames` are always set, so this is a real frame.
                let bit = (!self.bitmap[word]).trailing_zeros() as usize;
                let frame = word * 64 + bit;
                self.set(frame);
                self.free -= 1;
                self.hint = frame + 1;
                return Some(frame as u64 * FRAME_SIZE);
            }
        }
        None
    }

    /// Returns a frame handed out by [`Self::alloc`].
    pub fn free(&mut self, addr: u64) {
        assert!(
            addr.is_multiple_of(FRAME_SIZE),
            "free: {addr:#x} is not frame-aligned"
        );
        let frame = (addr / FRAME_SIZE) as usize;
        assert!(
            frame < self.frames && self.is_used(frame),
            "free: frame {addr:#x} is not allocated"
        );
        self.clear(frame);
        self.free += 1;
        self.hint = self.hint.min(frame);
    }

    pub fn free_frames(&self) -> usize {
        self.free
    }

    fn is_used(&self, frame: usize) -> bool {
        self.bitmap[frame / 64] & (1 << (frame % 64)) != 0
    }

    fn set(&mut self, frame: usize) {
        self.bitmap[frame / 64] |= 1 << (frame % 64);
    }

    fn clear(&mut self, frame: usize) {
        self.bitmap[frame / 64] &= !(1 << (frame % 64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    #[test]
    fn words_for_rounds_up() {
        assert_eq!(FrameAllocator::words_for(0), 0);
        assert_eq!(FrameAllocator::words_for(1), 1);
        assert_eq!(FrameAllocator::words_for(64 * FRAME_SIZE), 1);
        assert_eq!(FrameAllocator::words_for(64 * FRAME_SIZE + 1), 2);
    }

    #[test]
    fn new_allocator_has_nothing_to_give() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        assert_eq!(frames.free_frames(), 0);
        assert_eq!(frames.alloc(), None);
    }

    #[test]
    fn release_region_only_frees_whole_frames() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        // 0x1800..0x4800 fully contains frames 0x2000 and 0x3000 only.
        frames.release_region(0x1800, 0x3000);
        assert_eq!(frames.free_frames(), 2);
        let mut got = [frames.alloc().unwrap(), frames.alloc().unwrap()];
        got.sort();
        assert_eq!(got, [0x2000, 0x3000]);
        assert_eq!(frames.alloc(), None);
    }

    #[test]
    fn freed_frame_is_handed_out_again() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        frames.release_region(0x10000, 2 * FRAME_SIZE);
        let a = frames.alloc().unwrap();
        let _b = frames.alloc().unwrap();
        assert_eq!(frames.alloc(), None);
        frames.free(a);
        assert_eq!(frames.free_frames(), 1);
        assert_eq!(frames.alloc(), Some(a));
    }

    #[test]
    fn reserve_region_covers_partial_frames() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        frames.release_region(0, 8 * FRAME_SIZE);
        // 0x1800..0x2800 touches frames 0x1000 and 0x2000.
        frames.reserve_region(0x1800, 0x1000);
        assert_eq!(frames.free_frames(), 6);
        for _ in 0..6 {
            let addr = frames.alloc().unwrap();
            assert!(addr != 0x1000 && addr != 0x2000);
        }
    }

    #[test]
    fn never_hands_out_frames_past_max_addr() {
        // 10 frames tracked in a 64-bit word: bits 10..64 must stay in use.
        let mut bitmap = [0u64; 1];
        let mut frames = FrameAllocator::new(&mut bitmap, 10 * FRAME_SIZE);
        frames.release_region(0, 100 * FRAME_SIZE);
        assert_eq!(frames.free_frames(), 10);
        for _ in 0..10 {
            assert!(frames.alloc().unwrap() < 10 * FRAME_SIZE);
        }
        assert_eq!(frames.alloc(), None);
    }

    #[test]
    #[should_panic(expected = "is not allocated")]
    fn freeing_a_free_frame_panics() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        frames.release_region(0, MIB);
        frames.free(0x5000);
    }
}
```

- [ ] **Step 5: Run the tests, confirm they pass**

```powershell
cargo test --package kcore
```

Expect: `test result: ok. 7 passed; 0 failed`.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all
```

```powershell
git add -A
```

```powershell
git commit -m "Add workspace and physical frame allocator"
```

---

### Task 2: Build tool and a kernel that boots

This task produces the first bootable kernel and the tool that boots it. The machine starts UEFI firmware, the firmware starts Limine from the boot disk, and Limine loads the kernel and jumps to `kmain`. The kernel writes `remit: ready` to the serial port, which QEMU shows in the terminal.

**Files:**
- Modify: `Cargo.toml`
- Create: `.cargo/config.toml`
- Create: `boot/limine.conf`
- Create: `xtask/Cargo.toml`
- Create: `xtask/src/main.rs`
- Create: `kernel/Cargo.toml`
- Create: `kernel/build.rs`
- Create: `kernel/linker.ld`
- Create: `kernel/src/main.rs`
- Create: `kernel/src/limine.rs`
- Create: `kernel/src/serial.rs`
- Create: `kernel/src/qemu.rs`
- Create: `kernel/src/cpu/mod.rs`
- Test: `cargo xtask test` (boots the kernel in QEMU)

**Interfaces:**
- Consumes: the workspace from Task 1.
- Produces, as commands:
  - `cargo xtask build` builds the kernel and the boot folder `target/esp`
  - `cargo xtask run` boots it and prints the serial output until Ctrl+C
  - `cargo xtask test` runs the `kcore` tests, then boots a kernel built with `--features selftest`; it passes when QEMU exits with status 33
  - Environment overrides: `REMIT_QEMU` (path to QEMU), `REMIT_OVMF_CODE` and `REMIT_OVMF_VARS` (firmware files)
- Produces, in the kernel:
  - Cargo feature `selftest`
  - `kprint!` and `kprintln!` macros, used as `use crate::kprintln;`
  - `serial::init()`, `unsafe serial::force_unlock()`
  - `qemu::exit(code: qemu::ExitCode) -> !` with `ExitCode::Success` and `ExitCode::Failed`; the `qemu` module exists only with the `selftest` feature
  - `cpu::halt() -> !`
  - `limine::base_revision_supported() -> bool`
  - Serial line `remit: ready` in a normal build

- [ ] **Step 1: Add the build tool to the workspace**

Replace `Cargo.toml`:

```toml
[workspace]
resolver = "3"
members = ["crates/kcore", "xtask"]

[workspace.package]
version = "0.1.0"
edition = "2024"
```

`.cargo/config.toml`:

```toml
[alias]
xtask = "run --quiet --package xtask --"

[target.x86_64-unknown-none]
# The kernel is linked at a fixed address (see kernel/linker.ld).
rustflags = ["-C", "relocation-model=static"]
```

`boot/limine.conf`:

```text
timeout: 0
quiet: yes

/Remit
    protocol: limine
    path: boot():/remit-kernel
```

`xtask/Cargo.toml`:

```toml
[package]
name = "xtask"
version.workspace = true
edition.workspace = true
publish = false
```

`xtask/src/main.rs`:

```rust
//! Build tool for Remit: `cargo xtask <build|run|test>`.
//!
//! Builds the kernel for bare metal, lays out a boot disk folder with the
//! Limine bootloader, and starts it in QEMU.

use std::env;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const LIMINE_REPO: &str = "https://github.com/limine-bootloader/limine";
const LIMINE_TAG: &str = "v11.4.1-binary";
const KERNEL_TARGET: &str = "x86_64-unknown-none";
/// What QEMU exits with after the kernel writes 0x10 to the debug-exit port.
const QEMU_TEST_PASSED: i32 = 33;
const TEST_TIMEOUT: Duration = Duration::from_secs(120);

type Result<T> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let task = env::args().nth(1).unwrap_or_default();
    let result = match task.as_str() {
        "build" => build_image(false).map(|_| ()),
        "run" => run(),
        "test" => test(),
        _ => Err("usage: cargo xtask <build|run|test>".to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("xtask: {message}");
            ExitCode::FAILURE
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives one level below the workspace root")
        .to_path_buf()
}

fn cargo() -> Command {
    let mut command = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".to_string()));
    command.current_dir(root());
    command
}

fn check(command: &mut Command, what: &str) -> Result<()> {
    let status = command
        .status()
        .map_err(|error| format!("could not start {what}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what} failed ({status})"))
    }
}

/// Builds the kernel and returns the boot disk folder, relative to the root.
fn build_image(selftest: bool) -> Result<PathBuf> {
    let mut build = cargo();
    build.args([
        "build",
        "--release",
        "--package",
        "remit-kernel",
        "--target",
        KERNEL_TARGET,
    ]);
    if selftest {
        build.args(["--features", "selftest"]);
    }
    check(&mut build, "kernel build")?;

    let root = root();
    let limine = root.join("target/limine");
    if !limine.join("BOOTX64.EFI").exists() {
        println!("xtask: fetching Limine {LIMINE_TAG}");
        let _ = fs::remove_dir_all(&limine);
        check(
            Command::new("git")
                .args([
                    "-c",
                    "advice.detachedHead=false",
                    "clone",
                    "--quiet",
                    "--depth",
                    "1",
                ])
                .args(["--branch", LIMINE_TAG, LIMINE_REPO])
                .arg(&limine),
            "git clone of Limine",
        )?;
    }

    // A UEFI machine boots EFI/BOOT/BOOTX64.EFI from the disk. Limine reads
    // limine.conf from the same folder and loads the kernel named in it.
    let esp = PathBuf::from("target/esp");
    let boot_dir = root.join(&esp).join("EFI/BOOT");
    let copy = |from: PathBuf, to: PathBuf| {
        fs::copy(&from, &to)
            .map(|_| ())
            .map_err(|error| format!("copy {} -> {}: {error}", from.display(), to.display()))
    };
    fs::create_dir_all(&boot_dir)
        .map_err(|error| format!("create {}: {error}", boot_dir.display()))?;
    copy(limine.join("BOOTX64.EFI"), boot_dir.join("BOOTX64.EFI"))?;
    copy(root.join("boot/limine.conf"), boot_dir.join("limine.conf"))?;
    copy(
        root.join("target")
            .join(KERNEL_TARGET)
            .join("release/remit-kernel"),
        root.join(&esp).join("remit-kernel"),
    )?;
    Ok(esp)
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", env::consts::EXE_SUFFIX);
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(&file))
        .find(|candidate| candidate.is_file())
}

fn find_qemu() -> Result<PathBuf> {
    if let Some(path) = env::var_os("REMIT_QEMU") {
        return Ok(PathBuf::from(path));
    }
    if let Some(path) = find_on_path("qemu-system-x86_64") {
        return Ok(path);
    }
    let default = PathBuf::from(r"C:\Program Files\qemu\qemu-system-x86_64.exe");
    if default.is_file() {
        return Ok(default);
    }
    Err("qemu-system-x86_64 not found: install QEMU or set REMIT_QEMU to its path".to_string())
}

/// UEFI firmware for QEMU: the read-only code image and the template for
/// the variable store. QEMU ships both in its `share` folder.
fn find_firmware(qemu: &Path) -> Result<(PathBuf, PathBuf)> {
    if let (Some(code), Some(vars)) = (
        env::var_os("REMIT_OVMF_CODE"),
        env::var_os("REMIT_OVMF_VARS"),
    ) {
        return Ok((PathBuf::from(code), PathBuf::from(vars)));
    }
    let mut candidates = vec![
        (
            PathBuf::from("/usr/share/OVMF/OVMF_CODE_4M.fd"),
            PathBuf::from("/usr/share/OVMF/OVMF_VARS_4M.fd"),
        ),
        (
            PathBuf::from("/usr/share/qemu/edk2-x86_64-code.fd"),
            PathBuf::from("/usr/share/qemu/edk2-i386-vars.fd"),
        ),
    ];
    if let Some(dir) = qemu.parent() {
        candidates.insert(
            0,
            (
                dir.join("share/edk2-x86_64-code.fd"),
                dir.join("share/edk2-i386-vars.fd"),
            ),
        );
    }
    candidates
        .into_iter()
        .find(|(code, vars)| code.is_file() && vars.is_file())
        .ok_or_else(|| {
            "UEFI firmware not found: set REMIT_OVMF_CODE and REMIT_OVMF_VARS".to_string()
        })
}

fn qemu(esp: &Path) -> Result<Command> {
    let qemu = find_qemu()?;
    let (code, vars_template) = find_firmware(&qemu)?;
    // The firmware writes to its variable store, so each boot gets a fresh copy.
    let vars = root().join("target/ovmf-vars.fd");
    fs::copy(&vars_template, &vars)
        .map_err(|error| format!("copy {}: {error}", vars_template.display()))?;

    let mut command = Command::new(&qemu);
    command.current_dir(root());
    command.args(["-machine", "q35", "-cpu", "max", "-m", "256M"]);
    command.arg("-drive").arg(format!(
        "if=pflash,format=raw,readonly=on,file={}",
        code.display()
    ));
    command
        .arg("-drive")
        .arg(format!("if=pflash,format=raw,file={}", vars.display()));
    // QEMU presents the folder as a FAT disk.
    command.arg("-drive").arg(format!(
        "format=raw,file=fat:rw:{}",
        esp.to_string_lossy().replace('\\', "/")
    ));
    command.args(["-net", "none", "-display", "none", "-no-reboot"]);
    command.args(["-serial", "stdio"]);
    command.args(["-device", "isa-debug-exit,iobase=0xf4,iosize=0x04"]);
    Ok(command)
}

/// Starts QEMU, echoes the kernel's serial output, and returns QEMU's exit
/// status. `None` means the timeout hit and QEMU was killed.
fn boot(esp: &Path, timeout: Option<Duration>) -> Result<Option<i32>> {
    let started = Instant::now();
    let mut child = qemu(esp)?
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("could not start QEMU: {error}"))?;

    let stdout = child.stdout.take().expect("stdout was piped");
    let (done, finished) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(|line| line.ok()) {
            println!("{line}");
            if line.contains("remit: ready") {
                println!(
                    "xtask: {} ms from starting QEMU to ready",
                    started.elapsed().as_millis()
                );
            }
        }
        let _ = done.send(());
    });

    match timeout {
        None => {
            let _ = finished.recv();
        }
        Some(limit) => {
            if finished.recv_timeout(limit).is_err() {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(None);
            }
        }
    }
    let status = child
        .wait()
        .map_err(|error| format!("waiting for QEMU: {error}"))?;
    Ok(status.code())
}

fn run() -> Result<()> {
    let esp = build_image(false)?;
    println!("xtask: booting Remit (Ctrl+C to stop)");
    boot(&esp, None)?;
    Ok(())
}

fn test() -> Result<()> {
    check(cargo().args(["test", "--package", "kcore"]), "kcore tests")?;

    let esp = build_image(true)?;
    println!("xtask: booting Remit with self-tests");
    match boot(&esp, Some(TEST_TIMEOUT))? {
        Some(QEMU_TEST_PASSED) => {
            println!("xtask: kernel self-tests passed");
            Ok(())
        }
        Some(code) => Err(format!(
            "kernel self-tests failed (QEMU exit status {code})"
        )),
        None => Err(format!(
            "kernel self-tests timed out after {} s",
            TEST_TIMEOUT.as_secs()
        )),
    }
}
```

- [ ] **Step 2: Run the test command, confirm it fails**

```powershell
cargo xtask test
```

Expect: the 7 `kcore` tests pass, then FAIL with:

```text
error: cannot specify features for packages outside of workspace
xtask: kernel build failed (exit code: 101)
```

There is no kernel crate yet.

- [ ] **Step 3: Add the kernel crate**

Replace `Cargo.toml`:

```toml
[workspace]
resolver = "3"
members = ["crates/kcore", "kernel", "xtask"]
# `cargo build` and `cargo test` only touch crates that build for the host.
# The kernel builds for x86_64-unknown-none and is built by `cargo xtask`.
default-members = ["crates/kcore", "xtask"]

[workspace.package]
version = "0.1.0"
edition = "2024"
```

`kernel/Cargo.toml`:

```toml
[package]
name = "remit-kernel"
version.workspace = true
edition.workspace = true

[[bin]]
name = "remit-kernel"
path = "src/main.rs"
test = false
bench = false

[features]
# Run the in-kernel self-tests at boot, then exit QEMU with the result.
selftest = []

[dependencies]
spin = "0.12.3"
x86_64 = { version = "0.15.5", default-features = false, features = ["instructions"] }
```

`kernel/build.rs`:

```rust
fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg=-T{dir}/linker.ld");
    println!("cargo:rustc-link-arg=-zmax-page-size=0x1000");
    println!("cargo:rerun-if-changed=linker.ld");
}
```

`kernel/linker.ld`:

```ld
/* Remit kernel image layout. Limine loads the kernel into the top 2 GiB. */
OUTPUT_FORMAT(elf64-x86-64)
ENTRY(kmain)

PHDRS
{
    text   PT_LOAD FLAGS(5); /* read + execute */
    rodata PT_LOAD FLAGS(4); /* read */
    data   PT_LOAD FLAGS(6); /* read + write */
}

SECTIONS
{
    . = 0xffffffff80000000;

    .text : {
        *(.text .text.*)
    } :text

    . = ALIGN(4096);

    .rodata : {
        *(.rodata .rodata.*)
    } :rodata

    . = ALIGN(4096);

    .data : {
        *(.data .data.*)
        /* Limine scans between these markers for boot requests. */
        KEEP(*(.requests_start_marker))
        KEEP(*(.requests))
        KEEP(*(.requests_end_marker))
    } :data

    .bss : {
        *(.bss .bss.*)
        *(COMMON)
    } :data

    /DISCARD/ : {
        *(.eh_frame*)
        *(.note .note.*)
        *(.comment)
    }
}
```

- [ ] **Step 4: Write the kernel sources**

`kernel/src/limine.rs`:

```rust
//! The part of the Limine boot protocol that Remit uses (base revision 6).
//!
//! The kernel places request structures in its image. The bootloader finds
//! them by their magic numbers and fills in each `response` pointer before it
//! jumps to `kmain`.
//!
//! Spec: https://github.com/limine-bootloader/limine-protocol/blob/trunk/PROTOCOL.md

use core::cell::UnsafeCell;

const BASE_REVISION: u64 = 6;

struct BaseRevisionTag(UnsafeCell<[u64; 3]>);

// SAFETY: written once by the bootloader before any kernel code runs.
unsafe impl Sync for BaseRevisionTag {}

#[used]
#[unsafe(link_section = ".requests_start_marker")]
static START_MARKER: [u64; 4] = [
    0xf6b8f4b39de7d1ae,
    0xfab91a6940fcb9cf,
    0x785c6ed015d3e316,
    0x181e920a7852b9d9,
];

#[used]
#[unsafe(link_section = ".requests")]
static BASE_REVISION_TAG: BaseRevisionTag = BaseRevisionTag(UnsafeCell::new([
    0xf9562b2d5c95a6c8,
    0x6a7b384944536bdc,
    BASE_REVISION,
]));

#[used]
#[unsafe(link_section = ".requests_end_marker")]
static END_MARKER: [u64; 2] = [0xadc0e0531bb10d03, 0x9572709f31764c62];

/// The bootloader sets the third word of the tag to 0 when it supports the
/// requested base revision.
pub fn base_revision_supported() -> bool {
    // SAFETY: the tag is a valid, aligned `[u64; 3]`.
    unsafe {
        (BASE_REVISION_TAG.0.get() as *const u64)
            .add(2)
            .read_volatile()
            == 0
    }
}
```

`kernel/src/serial.rs`:

```rust
//! Kernel log output on the first serial port (COM1, 16550 UART).

use core::fmt::{self, Write};
use spin::Mutex;
use x86_64::instructions::port::Port;

const COM1: u16 = 0x3f8;

struct SerialPort;

static SERIAL: Mutex<SerialPort> = Mutex::new(SerialPort);

/// Configures COM1 for 115200 baud, 8 data bits, no parity, 1 stop bit.
pub fn init() {
    // SAFETY: these are the standard 16550 registers at the COM1 I/O ports.
    unsafe {
        Port::<u8>::new(COM1 + 1).write(0x00); // no interrupts
        Port::<u8>::new(COM1 + 3).write(0x80); // unlock the divisor registers
        Port::<u8>::new(COM1).write(0x01); // divisor low byte: 115200 baud
        Port::<u8>::new(COM1 + 1).write(0x00); // divisor high byte
        Port::<u8>::new(COM1 + 3).write(0x03); // 8N1, divisor locked again
        Port::<u8>::new(COM1 + 2).write(0xc7); // enable and clear the FIFOs
        Port::<u8>::new(COM1 + 4).write(0x03); // DTR and RTS on
    }
}

impl SerialPort {
    fn write_byte(&mut self, byte: u8) {
        // SAFETY: COM1 + 5 is the line status register, COM1 the data register.
        unsafe {
            // Bit 5: the transmit buffer has room.
            while Port::<u8>::new(COM1 + 5).read() & 0x20 == 0 {
                core::hint::spin_loop();
            }
            Port::<u8>::new(COM1).write(byte);
        }
    }
}

impl Write for SerialPort {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for byte in s.bytes() {
            if byte == b'\n' {
                self.write_byte(b'\r');
            }
            self.write_byte(byte);
        }
        Ok(())
    }
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    SERIAL.lock().write_fmt(args).unwrap();
}

/// Releases the serial lock no matter who holds it.
///
/// # Safety
/// Only for the panic handler, where the holder will never run again.
pub unsafe fn force_unlock() {
    // SAFETY: guaranteed by the caller.
    unsafe { SERIAL.force_unlock() }
}

#[macro_export]
macro_rules! kprint {
    ($($arg:tt)*) => { $crate::serial::_print(format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! kprintln {
    () => { $crate::kprint!("\n") };
    ($($arg:tt)*) => { $crate::kprint!("{}\n", format_args!($($arg)*)) };
}
```

`kernel/src/qemu.rs`:

```rust
//! Lets a test build end the QEMU session with a pass/fail result.
//!
//! `cargo xtask test` starts QEMU with an `isa-debug-exit` device on port
//! 0xf4. Writing `v` there makes QEMU exit with status `(v << 1) | 1`.

use x86_64::instructions::port::Port;

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum ExitCode {
    /// QEMU exits with status 33.
    Success = 0x10,
    /// QEMU exits with status 35.
    Failed = 0x11,
}

pub fn exit(code: ExitCode) -> ! {
    // SAFETY: port 0xf4 is the isa-debug-exit device under `cargo xtask test`.
    unsafe { Port::<u32>::new(0xf4).write(code as u32) };
    crate::cpu::halt()
}
```

`kernel/src/cpu/mod.rs`:

```rust
//! CPU control.

/// Stops this core for good. Interrupts are off, so `hlt` never returns.
pub fn halt() -> ! {
    loop {
        x86_64::instructions::hlt();
    }
}
```

`kernel/src/main.rs`:

```rust
//! Remit kernel entry point.

#![no_std]
#![no_main]

mod cpu;
mod limine;
#[cfg(feature = "selftest")]
mod qemu;
mod serial;

use core::panic::PanicInfo;

/// Limine jumps here in 64-bit mode with paging on and interrupts off.
#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    serial::init();
    assert!(
        limine::base_revision_supported(),
        "bootloader does not support Limine base revision 6"
    );

    // Until the self-test runner exists, a test build only proves that the
    // kernel boots.
    #[cfg(feature = "selftest")]
    qemu::exit(qemu::ExitCode::Success);

    #[cfg(not(feature = "selftest"))]
    {
        kprintln!("remit: ready");
        cpu::halt()
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // SAFETY: the code that held the lock, if any, never runs again.
    unsafe { serial::force_unlock() };
    kprintln!("\nKERNEL PANIC: {info}");

    #[cfg(feature = "selftest")]
    qemu::exit(qemu::ExitCode::Failed);

    #[cfg(not(feature = "selftest"))]
    cpu::halt()
}
```

- [ ] **Step 5: Run the test command, confirm it passes**

```powershell
cargo xtask test
```

Expect: after the firmware's own `BdsDxe:` lines, the last line is `xtask: kernel self-tests passed`.

If it prints `xtask: kernel self-tests timed out after 120 s`, QEMU started and the kernel never reached its exit. If nothing is printed after `xtask: booting Remit with self-tests`, QEMU itself is stuck: see Prerequisite 2.

- [ ] **Step 6: Boot the normal kernel**

```powershell
cargo xtask run
```

Expect, after the firmware lines:

```text
remit: ready
xtask: <number> ms from starting QEMU to ready
```

Stop it with Ctrl+C.

- [ ] **Step 7: Commit**

```powershell
cargo fmt --all
```

```powershell
git add -A
```

```powershell
git commit -m "Add build tool and bootable kernel skeleton"
```

---

### Task 3: In-kernel self-test runner

Kernel code cannot run under `cargo test`, so the kernel carries its own tests. A build with `--features selftest` runs them at boot. A failed assertion panics; the panic handler prints the reason and ends QEMU with a failure status. This task proves both the failing and the passing path.

**Files:**
- Create: `kernel/src/selftest.rs`
- Modify: `kernel/src/main.rs`
- Test: `cargo xtask test`

**Interfaces:**
- Consumes: `kprint!`, `kprintln!`, `qemu::exit`, `qemu::ExitCode` from Task 2.
- Produces:
  - `selftest::run() -> !`; the module exists only with the `selftest` feature
  - The test list `const TESTS: &[Test]` in `kernel/src/selftest.rs`, where `struct Test { name: &'static str, run: fn() }`. Later tasks add entries.
  - Serial lines `selftest: <name> ... ok` and `selftest: all N passed`

- [ ] **Step 1: Write a runner with a test that fails on purpose**

`kernel/src/selftest.rs`:

```rust
//! In-kernel tests, compiled in with `--features selftest`.
//!
//! They run at boot on the real (emulated) hardware, after all init. A failed
//! assertion panics, and the panic handler ends QEMU with a failure status.

use crate::{kprint, kprintln, qemu};

struct Test {
    name: &'static str,
    run: fn(),
}

const TESTS: &[Test] = &[Test {
    name: "runner: reports results",
    run: runner_reports_results,
}];

fn runner_reports_results() {
    assert_eq!(1 + 1, 3);
}

pub fn run() -> ! {
    kprintln!("selftest: running {} tests", TESTS.len());
    for test in TESTS {
        kprint!("selftest: {} ... ", test.name);
        (test.run)();
        kprintln!("ok");
    }
    kprintln!("selftest: all {} passed", TESTS.len());
    qemu::exit(qemu::ExitCode::Success)
}
```

Replace `kernel/src/main.rs`:

```rust
//! Remit kernel entry point.

#![no_std]
#![no_main]

mod cpu;
mod limine;
#[cfg(feature = "selftest")]
mod qemu;
#[cfg(feature = "selftest")]
mod selftest;
mod serial;

use core::panic::PanicInfo;

/// Limine jumps here in 64-bit mode with paging on and interrupts off.
#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    serial::init();
    assert!(
        limine::base_revision_supported(),
        "bootloader does not support Limine base revision 6"
    );

    #[cfg(feature = "selftest")]
    selftest::run();

    #[cfg(not(feature = "selftest"))]
    {
        kprintln!("remit: ready");
        cpu::halt()
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // SAFETY: the code that held the lock, if any, never runs again.
    unsafe { serial::force_unlock() };
    kprintln!("\nKERNEL PANIC: {info}");

    #[cfg(feature = "selftest")]
    qemu::exit(qemu::ExitCode::Failed);

    #[cfg(not(feature = "selftest"))]
    cpu::halt()
}
```

- [ ] **Step 2: Run it, confirm the failure is reported**

```powershell
cargo xtask test
```

Expect: FAIL, ending with:

```text
selftest: running 1 tests
selftest: runner: reports results ...
KERNEL PANIC: panicked at kernel\src\selftest.rs:19:5:
assertion `left == right` failed
  left: 2
 right: 3
xtask: kernel self-tests failed (QEMU exit status 35)
```

- [ ] **Step 3: Make the test correct**

In `kernel/src/selftest.rs`, change the `3` to a `2`:

```rust
fn runner_reports_results() {
    assert_eq!(1 + 1, 2);
}
```

- [ ] **Step 4: Run it, confirm it passes**

```powershell
cargo xtask test
```

Expect:

```text
selftest: running 1 tests
selftest: runner: reports results ... ok
selftest: all 1 passed
xtask: kernel self-tests passed
```

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
```

```powershell
git add -A
```

```powershell
git commit -m "Add in-kernel self-test runner"
```

---

### Task 4: CPU tables and exception handling

When the CPU hits a fault (a bad memory access, an invalid instruction) it looks up a handler in the interrupt descriptor table (IDT). Without one, any fault resets the machine with no message. This task installs the kernel's own segment table (GDT), a spare stack for double faults, and a handler for all 32 CPU exceptions that prints what happened.

The stubs are written in assembly inside `naked` functions, because stable Rust has no interrupt calling convention.

**Files:**
- Modify: `kernel/src/selftest.rs`
- Create: `kernel/src/cpu/gdt.rs`
- Create: `kernel/src/cpu/idt.rs`
- Modify: `kernel/src/cpu/mod.rs`
- Modify: `kernel/src/main.rs`
- Test: `cargo xtask test`

**Interfaces:**
- Consumes: `kprint!`, `kprintln!`, `qemu::exit`, `cpu::halt` from Task 2; the `TESTS` list from Task 3.
- Produces:
  - `cpu::init()` (calls `gdt::init()` then `idt::init()`)
  - `cpu::gdt::kernel_code_selector() -> u16`, `cpu::gdt::DOUBLE_FAULT_IST: u8`
  - `cpu::idt::TrapFrame` (`#[repr(C)]`, 22 `u64` fields: saved registers, `vector`, `error`, then `rip`, `cs`, `rflags`, `rsp`, `ss`)
  - `cpu::idt::breakpoint_count() -> u64`, only with the `selftest` feature
  - Panic text for faults: `page fault accessing 0x... (error 0x...) at rip 0x...` and `cpu exception N (error 0x...) at rip 0x...`
  - Self-tests `cpu::idt::tests::breakpoint_returns` and `cpu::idt::tests::trap_frame_matches_the_stub_pushes`

- [ ] **Step 1: Write the failing tests**

Replace `kernel/src/selftest.rs`. The placeholder test goes; the first real tests take its place.

```rust
//! In-kernel tests, compiled in with `--features selftest`.
//!
//! They run at boot on the real (emulated) hardware, after all init. A failed
//! assertion panics, and the panic handler ends QEMU with a failure status.

use crate::{cpu, kprint, kprintln, qemu};

struct Test {
    name: &'static str,
    run: fn(),
}

const TESTS: &[Test] = &[
    Test {
        name: "cpu: breakpoint returns",
        run: cpu::idt::tests::breakpoint_returns,
    },
    Test {
        name: "cpu: trap frame matches the stub pushes",
        run: cpu::idt::tests::trap_frame_matches_the_stub_pushes,
    },
];

pub fn run() -> ! {
    kprintln!("selftest: running {} tests", TESTS.len());
    for test in TESTS {
        kprint!("selftest: {} ... ", test.name);
        (test.run)();
        kprintln!("ok");
    }
    kprintln!("selftest: all {} passed", TESTS.len());
    qemu::exit(qemu::ExitCode::Success)
}
```

- [ ] **Step 2: Run it, confirm it fails**

```powershell
cargo xtask test
```

Expect: FAIL to compile, with ``error[E0433]: cannot find `idt` in `cpu` ``.

- [ ] **Step 3: Add the segment table**

`kernel/src/cpu/gdt.rs`:

```rust
//! The kernel's own segment table and task state segment.
//!
//! Limine's GDT lives in memory the kernel will later reclaim, and it has no
//! TSS. The TSS is what gives the double-fault handler a known-good stack.

use spin::Once;
use x86_64::VirtAddr;
use x86_64::instructions::segmentation::{CS, DS, ES, SS, Segment};
use x86_64::instructions::tables::load_tss;
use x86_64::structures::gdt::{Descriptor, GlobalDescriptorTable, SegmentSelector};
use x86_64::structures::tss::TaskStateSegment;

/// Interrupt-stack-table slot used by the double-fault gate (1-based, as the
/// IDT encodes it).
pub const DOUBLE_FAULT_IST: u8 = 1;

const DOUBLE_FAULT_STACK_SIZE: usize = 5 * 4096;
static mut DOUBLE_FAULT_STACK: [u8; DOUBLE_FAULT_STACK_SIZE] = [0; DOUBLE_FAULT_STACK_SIZE];

struct Selectors {
    code: SegmentSelector,
    data: SegmentSelector,
    tss: SegmentSelector,
}

static TSS: Once<TaskStateSegment> = Once::new();
static GDT: Once<(GlobalDescriptorTable, Selectors)> = Once::new();

pub fn init() {
    let tss = TSS.call_once(|| {
        let mut tss = TaskStateSegment::new();
        let stack_bottom = VirtAddr::from_ptr(&raw const DOUBLE_FAULT_STACK);
        // Stacks grow down, so the entry is the top of the array.
        tss.interrupt_stack_table[(DOUBLE_FAULT_IST - 1) as usize] =
            stack_bottom + DOUBLE_FAULT_STACK_SIZE as u64;
        tss
    });

    let (gdt, selectors) = GDT.call_once(|| {
        let mut gdt = GlobalDescriptorTable::new();
        let code = gdt.append(Descriptor::kernel_code_segment());
        let data = gdt.append(Descriptor::kernel_data_segment());
        let tss = gdt.append(Descriptor::tss_segment(tss));
        (gdt, Selectors { code, data, tss })
    });

    gdt.load();
    // SAFETY: the selectors index the table that was just loaded.
    unsafe {
        CS::set_reg(selectors.code);
        SS::set_reg(selectors.data);
        DS::set_reg(selectors.data);
        ES::set_reg(selectors.data);
        load_tss(selectors.tss);
    }
}

/// The selector every interrupt gate must name.
pub fn kernel_code_selector() -> u16 {
    GDT.get().expect("gdt::init has not run").1.code.0
}
```

- [ ] **Step 4: Add the interrupt table and exception path**

`kernel/src/cpu/idt.rs`:

```rust
//! Interrupt descriptor table and the CPU exception path.
//!
//! Every exception vector gets a small assembly stub. The stub pushes the
//! vector number (and a zero where the CPU pushes no error code), then jumps
//! to `trap_common`, which saves the registers and calls `trap_dispatch`.

use core::arch::{asm, naked_asm};
use core::sync::atomic::{AtomicU64, Ordering};

use spin::Once;
use x86_64::registers::control::Cr2;

use super::gdt;

/// Everything on the stack when `trap_dispatch` runs, lowest address first.
#[repr(C)]
#[derive(Debug)]
pub struct TrapFrame {
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub rbp: u64,
    pub rbx: u64,
    pub r11: u64,
    pub r10: u64,
    pub r9: u64,
    pub r8: u64,
    pub rdi: u64,
    pub rsi: u64,
    pub rdx: u64,
    pub rcx: u64,
    pub rax: u64,
    pub vector: u64,
    pub error: u64,
    // Pushed by the CPU:
    pub rip: u64,
    pub cs: u64,
    pub rflags: u64,
    pub rsp: u64,
    pub ss: u64,
}

const BREAKPOINT: u64 = 3;
const DOUBLE_FAULT: u64 = 8;
const PAGE_FAULT: u64 = 14;

static BREAKPOINTS: AtomicU64 = AtomicU64::new(0);

/// Number of breakpoint exceptions handled since boot.
#[cfg(feature = "selftest")]
pub fn breakpoint_count() -> u64 {
    BREAKPOINTS.load(Ordering::Relaxed)
}

extern "C" fn trap_dispatch(frame: &mut TrapFrame) {
    match frame.vector {
        BREAKPOINT => {
            BREAKPOINTS.fetch_add(1, Ordering::Relaxed);
        }
        PAGE_FAULT => panic!(
            "page fault accessing {:#x} (error {:#x}) at rip {:#x}",
            Cr2::read_raw(),
            frame.error,
            frame.rip
        ),
        vector => panic!(
            "cpu exception {} (error {:#x}) at rip {:#x}",
            vector, frame.error, frame.rip
        ),
    }
}

/// Saves the registers, calls `trap_dispatch(&mut TrapFrame)`, restores, returns.
///
/// On entry the stack holds the vector, the error code and the CPU's 5-word
/// frame. The CPU aligned the stack to 16 bytes before pushing its frame;
/// 5 + 2 + 15 pushed words keep it aligned at the `call`.
#[unsafe(naked)]
unsafe extern "C" fn trap_common() {
    naked_asm!(
        "push rax",
        "push rcx",
        "push rdx",
        "push rsi",
        "push rdi",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "push rbx",
        "push rbp",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "mov rdi, rsp",
        "cld",
        "call {dispatch}",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbp",
        "pop rbx",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rdi",
        "pop rsi",
        "pop rdx",
        "pop rcx",
        "pop rax",
        "add rsp, 16", // drop vector and error code
        "iretq",
        dispatch = sym trap_dispatch,
    )
}

macro_rules! trap_stubs {
    ($( $name:ident = $vector:literal $kind:ident ),* $(,)?) => {
        $( trap_stubs!(@stub $name, $vector, $kind); )*

        /// `(vector, stub address)` for every exception vector.
        const STUBS: &[(u8, unsafe extern "C" fn())] = &[ $( ($vector, $name) ),* ];
    };
    // The CPU pushes no error code for this vector: push a zero in its place.
    (@stub $name:ident, $vector:literal, plain) => {
        #[unsafe(naked)]
        unsafe extern "C" fn $name() {
            naked_asm!(
                "push 0",
                "push {vector}",
                "jmp {common}",
                vector = const $vector,
                common = sym trap_common,
            )
        }
    };
    // The CPU already pushed an error code.
    (@stub $name:ident, $vector:literal, error) => {
        #[unsafe(naked)]
        unsafe extern "C" fn $name() {
            naked_asm!(
                "push {vector}",
                "jmp {common}",
                vector = const $vector,
                common = sym trap_common,
            )
        }
    };
}

trap_stubs! {
    trap_0 = 0 plain,   // divide error
    trap_1 = 1 plain,   // debug
    trap_2 = 2 plain,   // non-maskable interrupt
    trap_3 = 3 plain,   // breakpoint
    trap_4 = 4 plain,   // overflow
    trap_5 = 5 plain,   // bound range exceeded
    trap_6 = 6 plain,   // invalid opcode
    trap_7 = 7 plain,   // device not available
    trap_8 = 8 error,   // double fault
    trap_9 = 9 plain,   // reserved
    trap_10 = 10 error, // invalid TSS
    trap_11 = 11 error, // segment not present
    trap_12 = 12 error, // stack-segment fault
    trap_13 = 13 error, // general protection fault
    trap_14 = 14 error, // page fault
    trap_15 = 15 plain, // reserved
    trap_16 = 16 plain, // x87 floating-point
    trap_17 = 17 error, // alignment check
    trap_18 = 18 plain, // machine check
    trap_19 = 19 plain, // SIMD floating-point
    trap_20 = 20 plain, // virtualization
    trap_21 = 21 error, // control protection
    trap_22 = 22 plain, // reserved
    trap_23 = 23 plain, // reserved
    trap_24 = 24 plain, // reserved
    trap_25 = 25 plain, // reserved
    trap_26 = 26 plain, // reserved
    trap_27 = 27 plain, // reserved
    trap_28 = 28 plain, // hypervisor injection
    trap_29 = 29 error, // VMM communication
    trap_30 = 30 error, // security
    trap_31 = 31 plain, // reserved
}

/// One 16-byte IDT entry.
#[repr(C)]
#[derive(Clone, Copy)]
struct Gate {
    offset_low: u16,
    selector: u16,
    ist: u8,
    flags: u8,
    offset_mid: u16,
    offset_high: u32,
    reserved: u32,
}

impl Gate {
    const MISSING: Gate = Gate {
        offset_low: 0,
        selector: 0,
        ist: 0,
        flags: 0,
        offset_mid: 0,
        offset_high: 0,
        reserved: 0,
    };

    fn new(handler: u64, selector: u16, ist: u8) -> Gate {
        Gate {
            offset_low: handler as u16,
            selector,
            ist,
            flags: 0x8e, // present, ring 0, interrupt gate (interrupts off on entry)
            offset_mid: (handler >> 16) as u16,
            offset_high: (handler >> 32) as u32,
            reserved: 0,
        }
    }
}

#[repr(C, packed)]
struct TablePointer {
    limit: u16,
    base: u64,
}

static IDT: Once<[Gate; 256]> = Once::new();

pub fn init() {
    let idt = IDT.call_once(|| {
        let selector = gdt::kernel_code_selector();
        let mut idt = [Gate::MISSING; 256];
        for &(vector, stub) in STUBS {
            let ist = if vector as u64 == DOUBLE_FAULT {
                gdt::DOUBLE_FAULT_IST
            } else {
                0
            };
            idt[vector as usize] = Gate::new(stub as usize as u64, selector, ist);
        }
        idt
    });

    let pointer = TablePointer {
        limit: (size_of::<[Gate; 256]>() - 1) as u16,
        base: idt.as_ptr() as u64,
    };
    // SAFETY: `pointer` describes a valid IDT that lives for the rest of the run.
    unsafe {
        asm!("lidt [{}]", in(reg) &pointer, options(readonly, nostack, preserves_flags));
    }
}

#[cfg(feature = "selftest")]
pub mod tests {
    use super::*;

    pub fn breakpoint_returns() {
        let before = breakpoint_count();
        x86_64::instructions::interrupts::int3();
        assert_eq!(breakpoint_count(), before + 1);
    }

    pub fn trap_frame_matches_the_stub_pushes() {
        // 15 saved registers + vector + error + the CPU's 5 words.
        assert_eq!(size_of::<TrapFrame>(), 22 * 8);
        assert_eq!(size_of::<Gate>(), 16);
    }
}
```

- [ ] **Step 5: Wire it into CPU init and the entry point**

Replace `kernel/src/cpu/mod.rs`:

```rust
//! CPU setup: segment tables and exception handling.

pub mod gdt;
pub mod idt;

pub fn init() {
    gdt::init();
    idt::init();
}

/// Stops this core for good. Interrupts are off, so `hlt` never returns.
pub fn halt() -> ! {
    loop {
        x86_64::instructions::hlt();
    }
}
```

Replace `kernel/src/main.rs`:

```rust
//! Remit kernel entry point.

#![no_std]
#![no_main]

mod cpu;
mod limine;
#[cfg(feature = "selftest")]
mod qemu;
#[cfg(feature = "selftest")]
mod selftest;
mod serial;

use core::panic::PanicInfo;

/// Limine jumps here in 64-bit mode with paging on and interrupts off.
#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    serial::init();
    assert!(
        limine::base_revision_supported(),
        "bootloader does not support Limine base revision 6"
    );
    cpu::init();

    #[cfg(feature = "selftest")]
    selftest::run();

    #[cfg(not(feature = "selftest"))]
    {
        kprintln!("remit: ready");
        cpu::halt()
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // SAFETY: the code that held the lock, if any, never runs again.
    unsafe { serial::force_unlock() };
    kprintln!("\nKERNEL PANIC: {info}");

    #[cfg(feature = "selftest")]
    qemu::exit(qemu::ExitCode::Failed);

    #[cfg(not(feature = "selftest"))]
    cpu::halt()
}
```

- [ ] **Step 6: Run it, confirm it passes**

```powershell
cargo xtask test
```

Expect:

```text
selftest: running 2 tests
selftest: cpu: breakpoint returns ... ok
selftest: cpu: trap frame matches the stub pushes ... ok
selftest: all 2 passed
xtask: kernel self-tests passed
```

- [ ] **Step 7: Commit**

```powershell
cargo fmt --all
```

```powershell
git add -A
```

```powershell
git commit -m "Add GDT, IDT and CPU exception handling"
```

---

### Task 5: Memory: frames, page mapping and heap

Limine hands the kernel a map of physical memory and a "direct map": all usable RAM mapped at one virtual offset. This task feeds the usable regions to the Task 1 allocator, adds `map_page` to create new virtual mappings, and maps a 1 MiB heap so the kernel can use `Box` and `Vec`.

One global allocator behind a lock is enough here. Per-core pools come with the scheduler in milestone K2.

**Files:**
- Modify: `kernel/src/selftest.rs`
- Modify: `kernel/Cargo.toml`
- Modify: `kernel/src/limine.rs`
- Create: `kernel/src/mem.rs`
- Modify: `kernel/src/main.rs`
- Test: `cargo xtask test`

**Interfaces:**
- Consumes:
  - `kcore::frames::{FrameAllocator, FRAME_SIZE}` with `words_for`, `new`, `release_region`, `reserve_region`, `alloc`, `free`, `free_frames` from Task 1
  - `cpu::init()` from Task 4, which must run first so a bad access prints a fault
  - The `TESTS` list from Task 3
- Produces, in `limine`:
  - `Request<T>::response(&self) -> Option<&'static T>`
  - `limine::HHDM: Request<HhdmResponse>` with field `offset: u64`
  - `limine::MEMMAP: Request<MemmapResponse>` with `entries() -> &'static [&'static MemmapEntry]`; `MemmapEntry { base: u64, length: u64, kind: u64 }`; `limine::MEMMAP_USABLE: u64 = 0`
- Produces, in `mem`:
  - `mem::init()`
  - `mem::phys_to_virt(phys: u64) -> *mut u8`
  - `mem::alloc_frame() -> Option<u64>`, `mem::free_frame(phys: u64)`, `mem::free_frames() -> usize`
  - `mem::map_page(virt: u64, phys: u64, flags: x86_64::structures::paging::PageTableFlags)`
  - `mem::HEAP_START: u64 = 0xffff_c000_0000_0000`, `mem::HEAP_SIZE: u64 = 1024 * 1024`
  - A global allocator, so `alloc::boxed::Box` and `alloc::vec::Vec` work after `mem::init()`
  - Self-tests `mem::tests::frames_are_distinct_and_writable`, `mapped_page_reaches_its_frame`, `heap_allocates_and_reuses`

- [ ] **Step 1: Write the failing tests**

Replace `kernel/src/selftest.rs`:

```rust
//! In-kernel tests, compiled in with `--features selftest`.
//!
//! They run at boot on the real (emulated) hardware, after all init. A failed
//! assertion panics, and the panic handler ends QEMU with a failure status.

use crate::{cpu, kprint, kprintln, mem, qemu};

struct Test {
    name: &'static str,
    run: fn(),
}

const TESTS: &[Test] = &[
    Test {
        name: "cpu: breakpoint returns",
        run: cpu::idt::tests::breakpoint_returns,
    },
    Test {
        name: "cpu: trap frame matches the stub pushes",
        run: cpu::idt::tests::trap_frame_matches_the_stub_pushes,
    },
    Test {
        name: "mem: frames are distinct and writable",
        run: mem::tests::frames_are_distinct_and_writable,
    },
    Test {
        name: "mem: mapped page reaches its frame",
        run: mem::tests::mapped_page_reaches_its_frame,
    },
    Test {
        name: "mem: heap allocates and reuses",
        run: mem::tests::heap_allocates_and_reuses,
    },
];

pub fn run() -> ! {
    kprintln!("selftest: running {} tests", TESTS.len());
    for test in TESTS {
        kprint!("selftest: {} ... ", test.name);
        (test.run)();
        kprintln!("ok");
    }
    kprintln!("selftest: all {} passed", TESTS.len());
    qemu::exit(qemu::ExitCode::Success)
}
```

- [ ] **Step 2: Run it, confirm it fails**

```powershell
cargo xtask test
```

Expect: FAIL to compile, with ``error[E0432]: unresolved import `crate::mem` ``.

- [ ] **Step 3: Add the dependencies**

Replace `kernel/Cargo.toml`:

```toml
[package]
name = "remit-kernel"
version.workspace = true
edition.workspace = true

[[bin]]
name = "remit-kernel"
path = "src/main.rs"
test = false
bench = false

[features]
# Run the in-kernel self-tests at boot, then exit QEMU with the result.
selftest = []

[dependencies]
kcore = { path = "../crates/kcore" }
linked_list_allocator = "0.10.6"
spin = "0.12.3"
x86_64 = { version = "0.15.5", default-features = false, features = ["instructions"] }
```

- [ ] **Step 4: Ask Limine for the direct map and the memory map**

Replace `kernel/src/limine.rs`:

```rust
//! The part of the Limine boot protocol that Remit uses (base revision 6).
//!
//! The kernel places request structures in its image. The bootloader finds
//! them by their magic numbers and fills in each `response` pointer before it
//! jumps to `kmain`.
//!
//! Spec: https://github.com/limine-bootloader/limine-protocol/blob/trunk/PROTOCOL.md

use core::cell::UnsafeCell;

const COMMON_MAGIC: [u64; 2] = [0xc7b1dd30df4c8b88, 0x0a82e883a194f07b];
const BASE_REVISION: u64 = 6;

#[repr(C)]
pub struct Request<T: 'static> {
    id: [u64; 4],
    revision: u64,
    response: UnsafeCell<*const T>,
}

// SAFETY: the bootloader writes `response` once, before any kernel code runs.
unsafe impl<T> Sync for Request<T> {}

impl<T> Request<T> {
    const fn new(id: [u64; 2]) -> Self {
        Self {
            id: [COMMON_MAGIC[0], COMMON_MAGIC[1], id[0], id[1]],
            revision: 0,
            response: UnsafeCell::new(core::ptr::null()),
        }
    }

    /// `None` when the bootloader did not answer this request.
    pub fn response(&self) -> Option<&'static T> {
        // SAFETY: the pointer is null or points at a response that lives in
        // bootloader-reclaimable memory, which the kernel never frees.
        unsafe { self.response.get().read_volatile().as_ref() }
    }
}

#[repr(C)]
pub struct HhdmResponse {
    pub revision: u64,
    /// Virtual address at which physical address 0 is mapped.
    pub offset: u64,
}

pub const MEMMAP_USABLE: u64 = 0;

#[repr(C)]
pub struct MemmapEntry {
    pub base: u64,
    pub length: u64,
    pub kind: u64,
}

#[repr(C)]
pub struct MemmapResponse {
    pub revision: u64,
    entry_count: u64,
    entries: *const &'static MemmapEntry,
}

impl MemmapResponse {
    pub fn entries(&self) -> &'static [&'static MemmapEntry] {
        // SAFETY: the bootloader guarantees `entries` points at `entry_count`
        // valid entry pointers.
        unsafe { core::slice::from_raw_parts(self.entries, self.entry_count as usize) }
    }
}

struct BaseRevisionTag(UnsafeCell<[u64; 3]>);

// SAFETY: written once by the bootloader before any kernel code runs.
unsafe impl Sync for BaseRevisionTag {}

#[used]
#[unsafe(link_section = ".requests_start_marker")]
static START_MARKER: [u64; 4] = [
    0xf6b8f4b39de7d1ae,
    0xfab91a6940fcb9cf,
    0x785c6ed015d3e316,
    0x181e920a7852b9d9,
];

#[used]
#[unsafe(link_section = ".requests")]
static BASE_REVISION_TAG: BaseRevisionTag = BaseRevisionTag(UnsafeCell::new([
    0xf9562b2d5c95a6c8,
    0x6a7b384944536bdc,
    BASE_REVISION,
]));

#[used]
#[unsafe(link_section = ".requests")]
pub static HHDM: Request<HhdmResponse> = Request::new([0x48dcf1cb8ad2b852, 0x63984e959a98244b]);

#[used]
#[unsafe(link_section = ".requests")]
pub static MEMMAP: Request<MemmapResponse> = Request::new([0x67cf3d9d378a806f, 0xe304acdfc50c3c62]);

#[used]
#[unsafe(link_section = ".requests_end_marker")]
static END_MARKER: [u64; 2] = [0xadc0e0531bb10d03, 0x9572709f31764c62];

/// The bootloader sets the third word of the tag to 0 when it supports the
/// requested base revision.
pub fn base_revision_supported() -> bool {
    // SAFETY: the tag is a valid, aligned `[u64; 3]`.
    unsafe {
        (BASE_REVISION_TAG.0.get() as *const u64)
            .add(2)
            .read_volatile()
            == 0
    }
}
```

- [ ] **Step 5: Add memory management**

`kernel/src/mem.rs`:

```rust
//! Memory management: physical frames, page mapping and the kernel heap.
//!
//! Milestone 1 uses one global frame allocator behind a lock. Per-core pools
//! arrive with the per-core scheduler in milestone 2.

use kcore::frames::{FRAME_SIZE, FrameAllocator};
use linked_list_allocator::LockedHeap;
use spin::{Mutex, Once};
use x86_64::registers::control::Cr3;
use x86_64::structures::paging::{
    FrameAllocator as PageTableFrameAllocator, Mapper, OffsetPageTable, Page, PageTable,
    PageTableFlags, PhysFrame, Size4KiB,
};
use x86_64::{PhysAddr, VirtAddr};

use crate::limine;

/// Start of the kernel heap's virtual range. Limine maps physical memory at
/// 0xffff_8000_0000_0000 and the kernel at 0xffff_ffff_8000_0000; this sits
/// between them.
pub const HEAP_START: u64 = 0xffff_c000_0000_0000;
pub const HEAP_SIZE: u64 = 1024 * 1024;

static HHDM_OFFSET: Once<u64> = Once::new();
static FRAMES: Mutex<Option<FrameAllocator<'static>>> = Mutex::new(None);
static MAPPER: Mutex<Option<OffsetPageTable<'static>>> = Mutex::new(None);

#[global_allocator]
static HEAP: LockedHeap = LockedHeap::empty();

pub fn init() {
    let hhdm = limine::HHDM
        .response()
        .expect("bootloader gave no direct-map offset")
        .offset;
    HHDM_OFFSET.call_once(|| hhdm);

    let memmap = limine::MEMMAP
        .response()
        .expect("bootloader gave no memory map");
    let usable = || {
        memmap
            .entries()
            .iter()
            .filter(|entry| entry.kind == limine::MEMMAP_USABLE)
    };

    let max_addr = usable()
        .map(|entry| entry.base + entry.length)
        .max()
        .expect("memory map has no usable region");
    assert!(
        hhdm + max_addr <= HEAP_START,
        "direct map overlaps the kernel heap range"
    );

    // The bitmap itself lives in the first usable region that can hold it.
    let words = FrameAllocator::words_for(max_addr);
    let bitmap_bytes = words as u64 * 8;
    let home = usable()
        .find(|entry| entry.length >= bitmap_bytes + FRAME_SIZE)
        .expect("no usable region can hold the frame bitmap");
    let bitmap_phys = home.base.next_multiple_of(FRAME_SIZE);
    // SAFETY: the range is usable RAM, mapped by the direct map, and nothing
    // else knows about it yet.
    let bitmap =
        unsafe { core::slice::from_raw_parts_mut(phys_to_virt(bitmap_phys) as *mut u64, words) };

    let mut frames = FrameAllocator::new(bitmap, max_addr);
    for entry in usable() {
        frames.release_region(entry.base, entry.length);
    }
    frames.reserve_region(bitmap_phys, bitmap_bytes);
    // Never hand out physical address 0: a null physical pointer should stay invalid.
    frames.reserve_region(0, FRAME_SIZE);
    *FRAMES.lock() = Some(frames);

    let (root, _) = Cr3::read();
    // SAFETY: CR3 holds the active root page table, which the direct map covers.
    let root = unsafe { &mut *(phys_to_virt(root.start_address().as_u64()) as *mut PageTable) };
    // SAFETY: the direct map places all physical memory at `hhdm`.
    *MAPPER.lock() = Some(unsafe { OffsetPageTable::new(root, VirtAddr::new(hhdm)) });

    let flags = PageTableFlags::PRESENT | PageTableFlags::WRITABLE | PageTableFlags::NO_EXECUTE;
    for offset in (0..HEAP_SIZE).step_by(FRAME_SIZE as usize) {
        let frame = alloc_frame().expect("out of memory while mapping the heap");
        map_page(HEAP_START + offset, frame, flags);
    }
    // SAFETY: the range was mapped just above and belongs to the heap alone.
    unsafe { HEAP.lock().init(HEAP_START as *mut u8, HEAP_SIZE as usize) };
}

/// Virtual address at which the direct map exposes physical address `phys`.
pub fn phys_to_virt(phys: u64) -> *mut u8 {
    (HHDM_OFFSET.get().expect("mem::init has not run") + phys) as *mut u8
}

/// Physical address of a free 4 KiB frame, now owned by the caller.
pub fn alloc_frame() -> Option<u64> {
    FRAMES
        .lock()
        .as_mut()
        .expect("mem::init has not run")
        .alloc()
}

/// Gives a frame from [`alloc_frame`] back.
#[allow(dead_code)] // only the self-tests free frames until milestone 2
pub fn free_frame(phys: u64) {
    FRAMES
        .lock()
        .as_mut()
        .expect("mem::init has not run")
        .free(phys)
}

#[allow(dead_code)] // only the self-tests read this until milestone 2
pub fn free_frames() -> usize {
    FRAMES
        .lock()
        .as_ref()
        .expect("mem::init has not run")
        .free_frames()
}

/// Maps the 4 KiB page at virtual address `virt` to the frame at `phys`.
/// Panics if the page is already mapped.
pub fn map_page(virt: u64, phys: u64, flags: PageTableFlags) {
    let page = Page::<Size4KiB>::containing_address(VirtAddr::new(virt));
    let frame = PhysFrame::containing_address(PhysAddr::new(phys));
    let mut mapper = MAPPER.lock();
    let mapper = mapper.as_mut().expect("mem::init has not run");
    // SAFETY: the caller owns `phys`, and the mapping is new, so no existing
    // reference can alias it.
    unsafe {
        mapper
            .map_to(page, frame, flags, &mut PageTableFrames)
            .expect("map_page failed")
            .flush();
    }
}

/// Supplies frames for new page tables.
struct PageTableFrames;

// SAFETY: every frame comes from the kernel frame allocator, so it is unused.
unsafe impl PageTableFrameAllocator<Size4KiB> for PageTableFrames {
    fn allocate_frame(&mut self) -> Option<PhysFrame> {
        alloc_frame().map(|phys| PhysFrame::containing_address(PhysAddr::new(phys)))
    }
}

#[cfg(feature = "selftest")]
pub mod tests {
    use super::*;
    use alloc::boxed::Box;
    use alloc::vec::Vec;

    pub fn frames_are_distinct_and_writable() {
        let before = free_frames();
        let a = alloc_frame().unwrap();
        let b = alloc_frame().unwrap();
        assert_ne!(a, b);
        assert_eq!(a % FRAME_SIZE, 0);
        assert_eq!(b % FRAME_SIZE, 0);
        // SAFETY: both frames were just allocated and the direct map covers them.
        unsafe {
            phys_to_virt(a).cast::<u64>().write(0x1111);
            phys_to_virt(b).cast::<u64>().write(0x2222);
            assert_eq!(phys_to_virt(a).cast::<u64>().read(), 0x1111);
            assert_eq!(phys_to_virt(b).cast::<u64>().read(), 0x2222);
        }
        free_frame(a);
        free_frame(b);
        assert_eq!(free_frames(), before);
    }

    pub fn mapped_page_reaches_its_frame() {
        const SCRATCH: u64 = 0xffff_d000_0000_0000;
        let frame = alloc_frame().unwrap();
        let flags = PageTableFlags::PRESENT | PageTableFlags::WRITABLE | PageTableFlags::NO_EXECUTE;
        map_page(SCRATCH, frame, flags);
        // SAFETY: SCRATCH was mapped to `frame` above; the direct map shows
        // the same frame at a second address.
        unsafe {
            (SCRATCH as *mut u64).write_volatile(0xdead_beef);
            assert_eq!(
                phys_to_virt(frame).cast::<u64>().read_volatile(),
                0xdead_beef
            );
        }
    }

    pub fn heap_allocates_and_reuses() {
        let boxed = Box::new(41u64);
        assert_eq!(*boxed + 1, 42);

        let numbers: Vec<u64> = (0..1000).collect();
        assert_eq!(numbers.iter().sum::<u64>(), 499_500);

        // Far more than HEAP_SIZE in total: only works if freed memory is reused.
        for _ in 0..10_000 {
            let block = Box::new([0u8; 1024]);
            assert_eq!(block[1023], 0);
        }
    }
}
```

- [ ] **Step 6: Call it from the entry point**

Replace `kernel/src/main.rs`:

```rust
//! Remit kernel entry point.

#![no_std]
#![no_main]

extern crate alloc;

mod cpu;
mod limine;
mod mem;
#[cfg(feature = "selftest")]
mod qemu;
#[cfg(feature = "selftest")]
mod selftest;
mod serial;

use core::panic::PanicInfo;

/// Limine jumps here in 64-bit mode with paging on and interrupts off.
#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    serial::init();
    assert!(
        limine::base_revision_supported(),
        "bootloader does not support Limine base revision 6"
    );
    cpu::init();
    mem::init();

    #[cfg(feature = "selftest")]
    selftest::run();

    #[cfg(not(feature = "selftest"))]
    {
        kprintln!("remit: ready");
        cpu::halt()
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // SAFETY: the code that held the lock, if any, never runs again.
    unsafe { serial::force_unlock() };
    kprintln!("\nKERNEL PANIC: {info}");

    #[cfg(feature = "selftest")]
    qemu::exit(qemu::ExitCode::Failed);

    #[cfg(not(feature = "selftest"))]
    cpu::halt()
}
```

- [ ] **Step 7: Run it, confirm it passes**

```powershell
cargo xtask test
```

Expect:

```text
selftest: running 5 tests
selftest: cpu: breakpoint returns ... ok
selftest: cpu: trap frame matches the stub pushes ... ok
selftest: mem: frames are distinct and writable ... ok
selftest: mem: mapped page reaches its frame ... ok
selftest: mem: heap allocates and reuses ... ok
selftest: all 5 passed
xtask: kernel self-tests passed
```

- [ ] **Step 8: Commit**

```powershell
cargo fmt --all
```

```powershell
git add -A
```

```powershell
git commit -m "Add frame allocation, page mapping and heap"
```

---

### Task 6: Boot clock

Fast boot is a goal of the project, so the kernel measures it from the first milestone. The CPU's timestamp counter (TSC) counts ticks since reset. Limine reports the counter's frequency and how long firmware and bootloader took. The kernel reads the counter on entry and again when init is done.

**Files:**
- Modify: `crates/kcore/src/lib.rs`
- Create: `crates/kcore/src/time.rs` (tests are in the same file)
- Modify: `kernel/src/selftest.rs`
- Modify: `kernel/src/limine.rs`
- Create: `kernel/src/time.rs`
- Modify: `kernel/src/main.rs`
- Create: `README.md`
- Test: `cargo test --package kcore`, then `cargo xtask test`

**Interfaces:**
- Consumes:
  - `limine::Request<T>` and its `response()` from Task 5
  - `kprintln!` from Task 2; the `TESTS` list from Task 3
- Produces, in `kcore::time`:
  - `ticks_to_micros(ticks: u64, hz: u64) -> u64` (panics when `hz` is 0)
  - `struct Micros(pub u64)`, which prints as `3.214 ms`
- Produces, in `limine`:
  - `limine::TSC_FREQUENCY: Request<TscFrequencyResponse>` with field `frequency: u64`
  - `limine::BOOTLOADER_PERFORMANCE: Request<BootloaderPerformanceResponse>` with fields `reset_usec`, `init_usec`, `exec_usec`
- Produces, in the kernel's `time`:
  - `time::mark_entry()`, `time::rdtsc() -> u64`
  - `time::since_entry() -> Option<Micros>`, `time::before_kernel() -> Option<Micros>`
  - `time::report_boot()`
  - Serial lines `boot: kernel ready in <n> ms` and `boot: firmware and bootloader took <n> ms`
  - Self-tests `time::tests::tsc_moves_forward` and `time::tests::boot_clock_is_running`

- [ ] **Step 1: Write the failing arithmetic tests**

Replace `crates/kcore/src/lib.rs`:

```rust
//! Kernel logic that does not touch hardware, so it can be tested on the host
//! with `cargo test -p kcore`.

#![cfg_attr(not(test), no_std)]

pub mod frames;
pub mod time;
```

`crates/kcore/src/time.rs`, tests only for now:

```rust
//! Time arithmetic for the boot clock.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_of_ticks_is_a_million_micros() {
        assert_eq!(ticks_to_micros(3_000_000_000, 3_000_000_000), 1_000_000);
    }

    #[test]
    fn partial_micros_round_down() {
        // 2999 ticks at 1 kHz is 2.999 s.
        assert_eq!(ticks_to_micros(2999, 1000), 2_999_000);
        // 1 tick at 3 MHz is a third of a microsecond.
        assert_eq!(ticks_to_micros(1, 3_000_000), 0);
    }

    #[test]
    fn large_tick_counts_do_not_overflow() {
        // A week of ticks at 4 GHz overflows u64 when multiplied by 1_000_000.
        let week = 7 * 24 * 3600;
        assert_eq!(
            ticks_to_micros(week * 4_000_000_000, 4_000_000_000),
            week * 1_000_000
        );
    }

    #[test]
    #[should_panic(expected = "counter frequency is zero")]
    fn zero_frequency_panics() {
        ticks_to_micros(1, 0);
    }

    #[test]
    fn micros_print_as_milliseconds() {
        assert_eq!(Micros(3214).to_string(), "3.214 ms");
        assert_eq!(Micros(5).to_string(), "0.005 ms");
        assert_eq!(Micros(1_840_000).to_string(), "1840.000 ms");
    }
}
```

- [ ] **Step 2: Run them, confirm they fail**

```powershell
cargo test --package kcore
```

Expect: FAIL to compile, with ``error[E0425]: cannot find function `ticks_to_micros` in this scope``.

- [ ] **Step 3: Implement the arithmetic**

Replace `crates/kcore/src/time.rs` with the full file:

```rust
//! Time arithmetic for the boot clock.

use core::fmt;

/// Converts a tick count from a counter running at `hz` ticks per second
/// into microseconds.
pub fn ticks_to_micros(ticks: u64, hz: u64) -> u64 {
    assert!(hz != 0, "counter frequency is zero");
    (ticks as u128 * 1_000_000 / hz as u128) as u64
}

/// A duration in microseconds that prints as milliseconds: `3.214 ms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Micros(pub u64);

impl fmt::Display for Micros {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:03} ms", self.0 / 1000, self.0 % 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_of_ticks_is_a_million_micros() {
        assert_eq!(ticks_to_micros(3_000_000_000, 3_000_000_000), 1_000_000);
    }

    #[test]
    fn partial_micros_round_down() {
        // 2999 ticks at 1 kHz is 2.999 s.
        assert_eq!(ticks_to_micros(2999, 1000), 2_999_000);
        // 1 tick at 3 MHz is a third of a microsecond.
        assert_eq!(ticks_to_micros(1, 3_000_000), 0);
    }

    #[test]
    fn large_tick_counts_do_not_overflow() {
        // A week of ticks at 4 GHz overflows u64 when multiplied by 1_000_000.
        let week = 7 * 24 * 3600;
        assert_eq!(
            ticks_to_micros(week * 4_000_000_000, 4_000_000_000),
            week * 1_000_000
        );
    }

    #[test]
    #[should_panic(expected = "counter frequency is zero")]
    fn zero_frequency_panics() {
        ticks_to_micros(1, 0);
    }

    #[test]
    fn micros_print_as_milliseconds() {
        assert_eq!(Micros(3214).to_string(), "3.214 ms");
        assert_eq!(Micros(5).to_string(), "0.005 ms");
        assert_eq!(Micros(1_840_000).to_string(), "1840.000 ms");
    }
}
```

- [ ] **Step 4: Run the tests, confirm they pass**

```powershell
cargo test --package kcore
```

Expect: `test result: ok. 12 passed; 0 failed`.

- [ ] **Step 5: Write the failing kernel tests**

Replace `kernel/src/selftest.rs`:

```rust
//! In-kernel tests, compiled in with `--features selftest`.
//!
//! They run at boot on the real (emulated) hardware, after all init. A failed
//! assertion panics, and the panic handler ends QEMU with a failure status.

use crate::{cpu, kprint, kprintln, mem, qemu, time};

struct Test {
    name: &'static str,
    run: fn(),
}

const TESTS: &[Test] = &[
    Test {
        name: "cpu: breakpoint returns",
        run: cpu::idt::tests::breakpoint_returns,
    },
    Test {
        name: "cpu: trap frame matches the stub pushes",
        run: cpu::idt::tests::trap_frame_matches_the_stub_pushes,
    },
    Test {
        name: "mem: frames are distinct and writable",
        run: mem::tests::frames_are_distinct_and_writable,
    },
    Test {
        name: "mem: mapped page reaches its frame",
        run: mem::tests::mapped_page_reaches_its_frame,
    },
    Test {
        name: "mem: heap allocates and reuses",
        run: mem::tests::heap_allocates_and_reuses,
    },
    Test {
        name: "time: tsc moves forward",
        run: time::tests::tsc_moves_forward,
    },
    Test {
        name: "time: boot clock is running",
        run: time::tests::boot_clock_is_running,
    },
];

pub fn run() -> ! {
    kprintln!("selftest: running {} tests", TESTS.len());
    for test in TESTS {
        kprint!("selftest: {} ... ", test.name);
        (test.run)();
        kprintln!("ok");
    }
    kprintln!("selftest: all {} passed", TESTS.len());
    qemu::exit(qemu::ExitCode::Success)
}
```

- [ ] **Step 6: Run it, confirm it fails**

```powershell
cargo xtask test
```

Expect: FAIL to compile, with ``error[E0432]: unresolved import `crate::time` ``.

- [ ] **Step 7: Ask Limine for the clock frequency and boot timing**

Replace `kernel/src/limine.rs`:

```rust
//! The part of the Limine boot protocol that Remit uses (base revision 6).
//!
//! The kernel places request structures in its image. The bootloader finds
//! them by their magic numbers and fills in each `response` pointer before it
//! jumps to `kmain`.
//!
//! Spec: https://github.com/limine-bootloader/limine-protocol/blob/trunk/PROTOCOL.md

use core::cell::UnsafeCell;

const COMMON_MAGIC: [u64; 2] = [0xc7b1dd30df4c8b88, 0x0a82e883a194f07b];
const BASE_REVISION: u64 = 6;

#[repr(C)]
pub struct Request<T: 'static> {
    id: [u64; 4],
    revision: u64,
    response: UnsafeCell<*const T>,
}

// SAFETY: the bootloader writes `response` once, before any kernel code runs.
unsafe impl<T> Sync for Request<T> {}

impl<T> Request<T> {
    const fn new(id: [u64; 2]) -> Self {
        Self {
            id: [COMMON_MAGIC[0], COMMON_MAGIC[1], id[0], id[1]],
            revision: 0,
            response: UnsafeCell::new(core::ptr::null()),
        }
    }

    /// `None` when the bootloader did not answer this request.
    pub fn response(&self) -> Option<&'static T> {
        // SAFETY: the pointer is null or points at a response that lives in
        // bootloader-reclaimable memory, which the kernel never frees.
        unsafe { self.response.get().read_volatile().as_ref() }
    }
}

#[repr(C)]
pub struct HhdmResponse {
    pub revision: u64,
    /// Virtual address at which physical address 0 is mapped.
    pub offset: u64,
}

pub const MEMMAP_USABLE: u64 = 0;

#[repr(C)]
pub struct MemmapEntry {
    pub base: u64,
    pub length: u64,
    pub kind: u64,
}

#[repr(C)]
pub struct MemmapResponse {
    pub revision: u64,
    entry_count: u64,
    entries: *const &'static MemmapEntry,
}

impl MemmapResponse {
    pub fn entries(&self) -> &'static [&'static MemmapEntry] {
        // SAFETY: the bootloader guarantees `entries` points at `entry_count`
        // valid entry pointers.
        unsafe { core::slice::from_raw_parts(self.entries, self.entry_count as usize) }
    }
}

#[repr(C)]
pub struct BootloaderPerformanceResponse {
    pub revision: u64,
    /// All three are microseconds relative to the same arbitrary point.
    pub reset_usec: u64,
    pub init_usec: u64,
    pub exec_usec: u64,
}

#[repr(C)]
pub struct TscFrequencyResponse {
    pub revision: u64,
    /// Ticks per second of the counter read by `rdtsc`.
    pub frequency: u64,
}

struct BaseRevisionTag(UnsafeCell<[u64; 3]>);

// SAFETY: written once by the bootloader before any kernel code runs.
unsafe impl Sync for BaseRevisionTag {}

#[used]
#[unsafe(link_section = ".requests_start_marker")]
static START_MARKER: [u64; 4] = [
    0xf6b8f4b39de7d1ae,
    0xfab91a6940fcb9cf,
    0x785c6ed015d3e316,
    0x181e920a7852b9d9,
];

#[used]
#[unsafe(link_section = ".requests")]
static BASE_REVISION_TAG: BaseRevisionTag = BaseRevisionTag(UnsafeCell::new([
    0xf9562b2d5c95a6c8,
    0x6a7b384944536bdc,
    BASE_REVISION,
]));

#[used]
#[unsafe(link_section = ".requests")]
pub static HHDM: Request<HhdmResponse> = Request::new([0x48dcf1cb8ad2b852, 0x63984e959a98244b]);

#[used]
#[unsafe(link_section = ".requests")]
pub static MEMMAP: Request<MemmapResponse> = Request::new([0x67cf3d9d378a806f, 0xe304acdfc50c3c62]);

#[used]
#[unsafe(link_section = ".requests")]
pub static BOOTLOADER_PERFORMANCE: Request<BootloaderPerformanceResponse> =
    Request::new([0x6b50ad9bf36d13ad, 0xdc4c7e88fc759e17]);

#[used]
#[unsafe(link_section = ".requests")]
pub static TSC_FREQUENCY: Request<TscFrequencyResponse> =
    Request::new([0x10f2ee1d87d195e4, 0xf747a2b78f6ddb31]);

#[used]
#[unsafe(link_section = ".requests_end_marker")]
static END_MARKER: [u64; 2] = [0xadc0e0531bb10d03, 0x9572709f31764c62];

/// The bootloader sets the third word of the tag to 0 when it supports the
/// requested base revision.
pub fn base_revision_supported() -> bool {
    // SAFETY: the tag is a valid, aligned `[u64; 3]`.
    unsafe {
        (BASE_REVISION_TAG.0.get() as *const u64)
            .add(2)
            .read_volatile()
            == 0
    }
}
```

- [ ] **Step 8: Add the boot clock**

`kernel/src/time.rs`:

```rust
//! The boot clock: how long the kernel took to get ready.
//!
//! The CPU's timestamp counter (TSC) counts ticks since reset. The bootloader
//! reports its frequency and how long firmware and bootloader took.

use core::sync::atomic::{AtomicU64, Ordering};

use kcore::time::{Micros, ticks_to_micros};

use crate::{kprintln, limine};

static ENTRY_TSC: AtomicU64 = AtomicU64::new(0);

pub fn rdtsc() -> u64 {
    // SAFETY: every x86-64 CPU has the `rdtsc` instruction.
    unsafe { core::arch::x86_64::_rdtsc() }
}

/// Call first thing in `kmain`.
pub fn mark_entry() {
    ENTRY_TSC.store(rdtsc(), Ordering::Relaxed);
}

/// Time since [`mark_entry`], or `None` when the TSC frequency is unknown.
pub fn since_entry() -> Option<Micros> {
    let hz = limine::TSC_FREQUENCY.response()?.frequency;
    if hz == 0 {
        return None;
    }
    let ticks = rdtsc() - ENTRY_TSC.load(Ordering::Relaxed);
    Some(Micros(ticks_to_micros(ticks, hz)))
}

/// Time from machine reset until the bootloader jumped to the kernel.
pub fn before_kernel() -> Option<Micros> {
    let perf = limine::BOOTLOADER_PERFORMANCE.response()?;
    Some(Micros(perf.exec_usec.saturating_sub(perf.reset_usec)))
}

pub fn report_boot() {
    match since_entry() {
        Some(kernel) => kprintln!("boot: kernel ready in {kernel}"),
        None => kprintln!("boot: kernel time unknown (bootloader gave no TSC frequency)"),
    }
    match before_kernel() {
        Some(earlier) => kprintln!("boot: firmware and bootloader took {earlier}"),
        None => kprintln!("boot: firmware and bootloader time unknown"),
    }
}

#[cfg(feature = "selftest")]
pub mod tests {
    use super::*;

    pub fn tsc_moves_forward() {
        let a = rdtsc();
        let b = rdtsc();
        assert!(b > a);
    }

    pub fn boot_clock_is_running() {
        assert!(ENTRY_TSC.load(Ordering::Relaxed) != 0);
        // Under QEMU with Limine 11 the frequency is always reported.
        let first = since_entry().expect("bootloader gave no TSC frequency");
        let second = since_entry().unwrap();
        assert!(second >= first);
    }
}
```

- [ ] **Step 9: Mark entry and report from the entry point**

Replace `kernel/src/main.rs`:

```rust
//! Remit kernel entry point.

#![no_std]
#![no_main]

extern crate alloc;

mod cpu;
mod limine;
mod mem;
#[cfg(feature = "selftest")]
mod qemu;
#[cfg(feature = "selftest")]
mod selftest;
mod serial;
mod time;

use core::panic::PanicInfo;

/// Limine jumps here in 64-bit mode with paging on and interrupts off.
#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    time::mark_entry();
    serial::init();
    assert!(
        limine::base_revision_supported(),
        "bootloader does not support Limine base revision 6"
    );
    cpu::init();
    mem::init();
    time::report_boot();

    #[cfg(feature = "selftest")]
    selftest::run();

    #[cfg(not(feature = "selftest"))]
    {
        kprintln!("remit: ready");
        cpu::halt()
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // SAFETY: the code that held the lock, if any, never runs again.
    unsafe { serial::force_unlock() };
    kprintln!("\nKERNEL PANIC: {info}");

    #[cfg(feature = "selftest")]
    qemu::exit(qemu::ExitCode::Failed);

    #[cfg(not(feature = "selftest"))]
    cpu::halt()
}
```

- [ ] **Step 10: Run it, confirm it passes**

```powershell
cargo xtask test
```

Expect (the two times vary):

```text
boot: kernel ready in 1.509 ms
boot: firmware and bootloader took 1761.341 ms
selftest: running 7 tests
selftest: cpu: breakpoint returns ... ok
selftest: cpu: trap frame matches the stub pushes ... ok
selftest: mem: frames are distinct and writable ... ok
selftest: mem: mapped page reaches its frame ... ok
selftest: mem: heap allocates and reuses ... ok
selftest: time: tsc moves forward ... ok
selftest: time: boot clock is running ... ok
selftest: all 7 passed
xtask: kernel self-tests passed
```

- [ ] **Step 11: Boot the normal kernel**

```powershell
cargo xtask run
```

Expect, after the firmware lines (times vary), then stop it with Ctrl+C:

```text
boot: kernel ready in 1.432 ms
boot: firmware and bootloader took 1561.466 ms
remit: ready
xtask: <number> ms from starting QEMU to ready
```

- [ ] **Step 12: Add the README**

`README.md`:

````markdown
# Remit

An operating system for hosting websites and game servers, written from
scratch in Rust.

Status: milestone K1. The kernel boots in QEMU, handles CPU faults, manages
memory and reports its boot time. It cannot host anything yet.

Design and roadmap: [docs/design/2026-12-11-remit-os.md](docs/design/2026-12-11-remit-os.md)

## Run it

Needs Rust (rustup installs the pinned version on first use), git and QEMU.

    cargo xtask run     boot in QEMU and print the serial log; Ctrl+C stops it
    cargo xtask test    host tests, then the in-kernel tests under QEMU

If QEMU is not on `PATH` or in `C:\Program Files\qemu`, set `REMIT_QEMU` to
the path of `qemu-system-x86_64`.

## Layout

| Path | Contents |
|---|---|
| `kernel/` | The kernel. Builds for `x86_64-unknown-none` only |
| `crates/kcore/` | Kernel logic that needs no hardware, tested on the host |
| `xtask/` | The build tool behind `cargo xtask` |
| `boot/` | Bootloader configuration |
| `docs/` | Design, roadmap and plans |
````

- [ ] **Step 13: Commit**

```powershell
cargo fmt --all
```

```powershell
git add -A
```

```powershell
git commit -m "Report boot time from the TSC"
```

---

## Done when

- [ ] `cargo xtask test` ends with `selftest: all 7 passed` and `xtask: kernel self-tests passed`.
- [ ] `cargo xtask run` prints both `boot:` lines and `remit: ready`.
- [ ] `cargo build --release --package remit-kernel --target x86_64-unknown-none` prints no warnings, with and without `--features selftest`.
- [ ] `cargo fmt --all -- --check` prints nothing.

| K1 requirement | Task |
|---|---|
| Boots in QEMU | 2 |
| Tests run automatically | 1, 2, 3 |
| Handles CPU faults | 4 |
| Manages memory | 1, 5 |
| Reports its boot time | 6 |

## Left for later milestones

- Interrupts from devices and timers, and more than one core (K2).
- Per-core memory pools in place of the one locked allocator (K2).
- Reclaiming the memory Limine marks "bootloader reclaimable" (K2).
- A test that triggers a double fault to prove its stack works.
