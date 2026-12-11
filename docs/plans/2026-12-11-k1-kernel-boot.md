# K1 Kernel Boot Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** Remit boots in QEMU, reports its boot time, handles CPU faults, manages memory, and tests itself with one command, on this PC and on GitHub Actions.

**Architecture:** A `no_std` Rust kernel that the Limine bootloader loads on a UEFI machine. Logic that needs no hardware lives in the `kcore` crate and is tested on the PC. Hardware code lives in the `kernel` crate and is tested by booting it in QEMU with tests compiled in. `cargo xtask` builds the boot disk folder and boots it: in a QEMU on `PATH` when one starts, otherwise in a Docker container. A GitHub Actions workflow runs the same commands on every push to the pull request.

**Tech stack:** Rust 1.97.1 (stable), target `x86_64-unknown-none`. Limine v11.4.1 (binary release, commit `5be26a7`), boot protocol base revision 6. Crates: `x86_64` 0.15.5, `spin` 0.12.3, `linked_list_allocator` 0.10.6. QEMU 10.0.13 from Debian 13 in Docker on this PC; QEMU 8.2.2 from Ubuntu 24.04 in CI.

Design and roadmap: [docs/design/2026-12-11-remit-os.md](../design/2026-12-11-remit-os.md). This plan covers milestone K1 only.

## What was checked, and what was not

Checked on 2026-12-11, on the Windows 11 PC this repository lives on:

- **Every file in this plan.** A script copied each file block out of this document into an empty folder, task by task, and every "confirm it fails" and "confirm it passes" command was run there. The quoted outputs are the ones that appeared. Times and addresses vary from run to run.
- **Host builds on Windows**, with plain `cargo` after `tools\setup-windows.ps1` (Task 1). No Visual Studio command prompt was used.
- **Boots**, in QEMU 10.0.13 inside the Docker container that `cargo xtask` starts.
- **The CI commands**, in an `ubuntu:24.04` container with that distribution's own QEMU 8.2.2 and firmware. This is the path that uses a QEMU on `PATH` and no Docker.
- **The double-fault stack**, both ways: the test passes with the stack, and the machine resets without it (Task 6).
- **How `cargo xtask` copes with this PC:** it skips the installed QEMU that does not start, stops a boot that hangs after 120 s, and removes a container left by an interrupted run.
- **Versions.** `x86_64` 0.15.5, `spin` 0.12.3 and `linked_list_allocator` 0.10.6 are the newest stable releases. Rust 1.100.1 and Limine 12.9.6 exist; the plan stays on Rust 1.97.1 and Limine v11.4.1, which are the versions everything here was run with.

Not checked:

- **The GitHub Actions workflow has never run.** Nothing was pushed while writing this plan. Its commands were rehearsed in a container (above), and the `gh` outputs quoted in Task 4 are what the `gh` manual describes, not observed output. Task 4 is where this gets tested for real.
- **Ctrl+C in `cargo xtask run`.** The boot itself was checked; stopping it was done by ending the process, which leaves the container for the next run to remove.
- **A QEMU installed on Windows.** The one on this PC does not start, so the plan does not use it. Running a Windows QEMU with the firmware beside it is written but untested.
- **macOS, a Linux desktop, real hardware, and hardware virtualization.** QEMU always runs with software emulation (`-accel tcg`).
- **Why a build script sometimes crashes on this PC.** See "This PC" below. The plan works around it; the cause is not proven.

Treat the plan as a hypothesis. Where a step's result differs from what is written, stop and find out why before going on.

## Changed after the first execution

The plan was executed once, on 2026-12-11, and every step gave the result written here. Two things changed afterwards:

- **GitHub Actions has run.** The check `Lint, host tests and boot test` passed on every push of pull request 1, with QEMU 8.2.2. The `gh` outputs quoted in Task 4 matched what appeared.
- **A code review led to six fixes** in `xtask/src/main.rs` (Task 2) and `tools/setup-windows.ps1` (Task 1). The two file blocks in this plan now hold the fixed files. In the first execution the fixes are a separate, eleventh commit: `fix(xtask): harden the boot runner and the Windows setup script`.

The fixes, and how each was checked on this PC:

| Fix | Checked by |
|---|---|
| Serial and cargo output is read as bytes, so a byte that is not UTF-8 cannot end the reading early and defeat the 120 s timeout | A unit test in `xtask` (`cargo test --package xtask`). The hang itself was not reproduced |
| Limine is fetched again when `target/limine` is not at `LIMINE_COMMIT` | Moving `target/limine` to another commit, then `cargo xtask build` |
| A second boot is refused while the `cargo xtask` that owns the `remit-qemu` container is alive; a container whose owner is gone is still removed | Two boots at once, then stopping the first `xtask` and booting again |
| The kernel is copied from `CARGO_TARGET_DIR` when that is set. A `build.target-dir` in a cargo config is not read | A build with the variable set |
| An exit status other than 33, 35 and 0 is reported as a QEMU or Docker failure, not as a failed self-test | Not triggered; it compiles and lints |
| `setup-windows.ps1` changes only the `LIB` line of an existing `.cargo/local.toml` | Running it on a file with other settings, and with no file |

`cargo xtask lint`, `cargo xtask test` and `cargo xtask run` were run again with the fixed files, on this PC and in CI. The tasks were not executed again from an empty folder with the new blocks.

## This PC

Three things about the PC at `C:\Development\Remit` shaped this plan. Each was reproduced on 2026-12-11.

| Problem | Symptom | What the plan does |
|---|---|---|
| Rust picks Visual Studio 2026, which has no x64 C++ libraries. Visual Studio 2022 Build Tools has them | `LINK : fatal error LNK1104: cannot open file 'msvcrt.lib'` on every host build | Task 1 runs `tools\setup-windows.ps1` once. It writes the library folder to `.cargo\local.toml`, which git ignores |
| QEMU 11.1.92 from winget is missing `SDL3.dll` | `qemu-system-x86_64.exe` exits at once, or waits forever behind a hidden error dialog | `cargo xtask` runs QEMU in Docker. It only uses a local QEMU that is on `PATH` and answers `--version` within 5 s |
| The build script of the `rustversion` crate, which `x86_64` depends on, crashes at random the first time it runs | ``error: failed to run custom build command for `rustversion v1.0.23` `` with `(exit code: 0xc0000005, STATUS_ACCESS_VIOLATION)` | `cargo xtask` retries a kernel build once when it sees exactly that crash, and prints `xtask: a build script crashed with STATUS_ACCESS_VIOLATION; trying once more` |

What is known about the build-script crash:

- It hit 23 of 104 fresh builds of that build script here, including 2 of 24 in a pure Visual Studio 2022 command prompt. So it is not caused by `setup-windows.ps1`.
- The same program then ran 240 times in a row without a crash when started by hand, and it never crashed in 48 builds when the crate was built from a local copy in place of the cargo registry.
- The two other build scripts in the kernel build never crashed, and no build in a Linux container did.
- Cargo keeps the build script's result, so the crash can only happen on the first kernel build after `target/` is emptied or the Rust version changes.
- Sophos Intercept X runs on this PC and loads a library into every program. That makes it the suspect. It is not proven, and changing its settings is not part of this plan.

Docker Desktop must be running for `cargo xtask run` and `cargo xtask test`. Check with:

```powershell
docker info --format '{{.ServerVersion}}'
```

Expect a version number, such as `29.10.1`. An error that mentions the daemon or a pipe means Docker Desktop is not started.

## Global Constraints

- Rust stable 1.97.1, pinned in `rust-toolchain.toml`. No nightly features.
- The kernel builds for `x86_64-unknown-none` with zero warnings, with and without `--features selftest`. `cargo xtask lint` enforces this from Task 2 on.
- No crates beyond `x86_64`, `spin` and `linked_list_allocator`. `xtask` uses the standard library only. The Limine protocol structures are defined in `kernel/src/limine.rs`; the `limine` crate 0.6.5 needs nightly Rust.
- Tools depend on these exact serial lines: `remit: ready`, `selftest: all N passed`, `KERNEL PANIC:`.
- Run every command from the repository root, `C:\Development\Remit`, in PowerShell.
- Never start `qemu-system-x86_64.exe` by hand on this PC without a timeout. Use `cargo xtask`.
- Do not run `cargo build --workspace` or `cargo test --workspace`: the kernel cannot link for Windows, and the error is `LNK1561: entry point must be defined`. Plain `cargo build` and `cargo test` skip the kernel. `cargo check --workspace` works.
- All work happens on the branch `feature/k1-kernel-boot`, created in Task 1. Nothing is committed to `main`.
- Commit messages follow Conventional Commits: `type(scope): summary`, in the imperative, with the types `feat`, `fix`, `test`, `docs`, `ci` and `chore`. Each task gives its message.
- No `Co-Authored-By` line and no "Generated with" line in any commit or pull request.
- Before every `git commit`, `git push` and `gh pr` command: show the author the exact message or text and wait for a yes. Approval of this plan does not cover them.
- Before every commit, run `git status --short` and check that only files from the task's **Files** list appear, plus `Cargo.lock`. `.cargo/local.toml` and `target/` must never appear.

## File map

| File | Responsibility |
|---|---|
| `Cargo.toml` | Workspace: lists the three crates; keeps the kernel out of host builds |
| `Cargo.lock` | Exact dependency versions. Written by cargo, committed |
| `rust-toolchain.toml` | Pins Rust 1.97.1 and the bare-metal target |
| `.cargo/config.toml` | The `cargo xtask` alias; kernel link settings; includes `local.toml` |
| `.gitattributes`, `.gitignore` | LF line endings everywhere; ignore `target/` and `.cargo/local.toml` |
| `LICENSE-MIT`, `LICENSE-APACHE` | The two licenses the code is offered under |
| `tools/setup-windows.ps1` | Fixes host linking on a PC with the Visual Studio problem above |
| `tools/qemu/Dockerfile` | QEMU and UEFI firmware for machines without a working QEMU |
| `.github/workflows/ci.yml` | Runs `cargo xtask lint` and `cargo xtask test` on GitHub |
| `boot/limine.conf` | Tells Limine which kernel to load |
| `crates/kcore/src/frames.rs` | Physical frame allocator (bitmap). No hardware access |
| `crates/kcore/src/time.rs` | Tick-to-time arithmetic. No hardware access |
| `kernel/build.rs`, `kernel/linker.ld` | Where the kernel image's sections go in memory |
| `kernel/src/main.rs` | Entry point: init order, panic handler |
| `kernel/src/limine.rs` | Limine boot protocol structures and requests |
| `kernel/src/serial.rs` | Serial port driver; `kprint!` and `kprintln!` |
| `kernel/src/qemu.rs` | Ends a QEMU test run with pass or fail |
| `kernel/src/cpu/mod.rs` | CPU init order; `halt` |
| `kernel/src/cpu/gdt.rs` | Segment table, task state segment, double-fault stack |
| `kernel/src/cpu/idt.rs` | Interrupt table, exception stubs, exception handler |
| `kernel/src/mem.rs` | Frame allocator wiring, page mapping, heap |
| `kernel/src/time.rs` | Boot clock from the CPU timestamp counter |
| `kernel/src/selftest.rs` | In-kernel test list and runner |
| `xtask/src/main.rs` | `cargo xtask build`, `run`, `test`, `lint` |
| `README.md` | What Remit is and how to run it |

## Reading the boot output

Every boot prints the firmware's own lines before the kernel's. They look like this and are not errors:

```text
BdsDxe: loading Boot0001 "UEFI QEMU HARDDISK QM00001 " from PciRoot(0x0)/Pci(0x1F,0x2)/Sata(0x0,0xFFFF,0x0)
BdsDxe: starting Boot0001 "UEFI QEMU HARDDISK QM00001 " from PciRoot(0x0)/Pci(0x1F,0x2)/Sata(0x0,0xFFFF,0x0)
```

The firmware also sends screen-control codes, which show up as `[2J[01;01H[=3h` before the first line and as `[01;01H[01;01H` in front of the kernel's first line. The "Expect" blocks below leave both out.

The first `cargo xtask test` or `cargo xtask run` also prints `xtask: fetching Limine v11.4.1` and, when it uses Docker, `xtask: building Docker image remit-qemu:1 (first run only)` followed by an image id. That build takes about a minute.

---

### Task 1: Workspace, host toolchain and physical frame allocator

RAM is handed out in 4 KiB pieces called frames. This task sets up the repository so that Rust builds and links on this PC, then builds the allocator that tracks which frames are free, as plain Rust that runs and is tested on the PC. The kernel starts using it in Task 7.

**Files:**
- Create: `.gitattributes`
- Create: `.gitignore`
- Create: `Cargo.toml`
- Create: `rust-toolchain.toml`
- Create: `.cargo/config.toml`
- Create: `tools/setup-windows.ps1`
- Create: `LICENSE-MIT`
- Create: `LICENSE-APACHE`
- Create: `crates/kcore/Cargo.toml`
- Create: `crates/kcore/src/lib.rs`
- Create: `crates/kcore/src/frames.rs` (tests are in the same file)

**Interfaces:**
- Consumes: the repository at `main`, which holds only `docs/`.
- Produces: the branch `feature/k1-kernel-boot`.
- Produces: `.cargo/local.toml`, a file for settings of one machine. `.cargo/config.toml` includes it when it exists, and git ignores it.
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

- [ ] **Step 1: Create the branch**

```powershell
git switch main
```

```powershell
git pull --ff-only
```

```powershell
git switch --create feature/k1-kernel-boot
```

Expect: `Switched to a new branch 'feature/k1-kernel-boot'`.

- [ ] **Step 2: Create the workspace files**

`.gitattributes`:

```text
# One line-ending style on every OS, so files built on Windows and in CI match.
* text=auto eol=lf
```

`.gitignore`:

```text
/target
/.cargo/local.toml
```

`Cargo.toml`:

```toml
[workspace]
resolver = "3"
members = ["crates/kcore"]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "MIT OR Apache-2.0"
repository = "https://github.com/m-de-graaff/remit"
publish = false
```

`rust-toolchain.toml`:

```toml
[toolchain]
channel = "1.97.1"
targets = ["x86_64-unknown-none"]
components = ["rustfmt", "clippy"]
```

`.cargo/config.toml`:

```toml
# Machine-specific settings, written by tools/setup-windows.ps1. Not committed.
include = [{ path = "local.toml", optional = true }]
```

`crates/kcore/Cargo.toml`:

```toml
[package]
name = "kcore"
version.workspace = true
edition.workspace = true
license.workspace = true
repository.workspace = true
publish.workspace = true
```

`crates/kcore/src/lib.rs`:

```rust
//! Kernel logic that does not touch hardware, so it can be tested on the host
//! with `cargo test --package kcore`.

#![cfg_attr(not(test), no_std)]
```

`tools/setup-windows.ps1`:

```powershell
# Makes Rust able to link Windows programs on a PC where it picks a Visual
# Studio install without the x64 C++ libraries. The symptom is:
#
#     LINK : fatal error LNK1104: cannot open file 'msvcrt.lib'
#
# The script finds an install that has the libraries and writes its library
# folder to .cargo/local.toml. .cargo/config.toml includes that file and git
# ignores it. Run it again at any time; it changes nothing when linking works.

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$localConfig = Join-Path $root '.cargo\local.toml'

# Builds an empty program inside the repository, so the build uses the
# repository's Rust version and cargo configuration.
function Test-HostLink {
    $dir = Join-Path $root 'target\linktest'
    New-Item -ItemType Directory -Force (Join-Path $dir 'src') | Out-Null
    Set-Content (Join-Path $dir 'Cargo.toml') "[package]`nname = `"linktest`"`nversion = `"0.0.0`"`nedition = `"2024`"`n`n[workspace]`n"
    Set-Content (Join-Path $dir 'src\main.rs') 'fn main() {}'
    Push-Location $dir
    try {
        cmd /c 'cargo build --quiet >nul 2>&1'
        return $LASTEXITCODE -eq 0
    }
    finally {
        Pop-Location
    }
}

if (Test-HostLink) {
    Write-Host 'setup-windows: Rust links Windows programs. Nothing to do.'
    exit 0
}

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path $vswhere)) {
    throw 'setup-windows: no Visual Studio found. Install "Build Tools for Visual Studio" with the workload "Desktop development with C++".'
}

# Every install that has the x64 C++ tools, newest first.
$installs = & $vswhere -products * -sort -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$libDir = $null
foreach ($install in $installs) {
    $versionFile = Join-Path $install 'VC\Auxiliary\Build\Microsoft.VCToolsVersion.default.txt'
    if (-not (Test-Path $versionFile)) { continue }
    $version = (Get-Content $versionFile -TotalCount 1).Trim()
    $candidate = Join-Path $install "VC\Tools\MSVC\$version\lib\x64"
    if (Test-Path (Join-Path $candidate 'msvcrt.lib')) {
        $libDir = $candidate
        break
    }
}
if (-not $libDir) {
    throw 'setup-windows: no Visual Studio install has the x64 C++ libraries. Open Visual Studio Installer, choose Modify, and add the workload "Desktop development with C++".'
}

# A quoted TOML string, so that any character in the path is safe.
$libLine = 'LIB = "' + $libDir.Replace('\', '\\').Replace('"', '\"') + '"'
if (Test-Path $localConfig) {
    # The file may hold other settings of this machine: change the LIB line only.
    $lines = @(Get-Content $localConfig)
    if ($lines -match '^\s*LIB\s*=') {
        $lines = $lines -replace '^\s*LIB\s*=.*$', $libLine
    }
    elseif ($lines -contains '[env]') {
        $lines = $lines | ForEach-Object { $_; if ($_ -eq '[env]') { $libLine } }
    }
    else {
        $lines += '', '[env]', $libLine
    }
    Set-Content $localConfig $lines
}
else {
    Set-Content $localConfig "# Written by tools/setup-windows.ps1. Not committed.`n[env]`n$libLine`n"
}
Write-Host "setup-windows: wrote $localConfig"
Write-Host "setup-windows: LIB = $libDir"

if (-not (Test-HostLink)) {
    throw 'setup-windows: linking still fails. Run "cargo build" in target\linktest to see the error.'
}
Write-Host 'setup-windows: Rust links Windows programs now.'
```

- [ ] **Step 3: Run the host tests, confirm they fail to link**

```powershell
cargo test --package kcore
```

The first cargo command in the repository may first download Rust 1.97.1; that is rustup reading `rust-toolchain.toml`.

Expect on this PC: FAIL, ending with:

```text
  = note: LINK : fatal error LNK1104: cannot open file 'msvcrt.lib'

error: could not compile `kcore` (lib test) due to 1 previous error
```

If it prints `test result: ok. 0 passed` instead, linking already works on this machine. Skip Step 4.

- [ ] **Step 4: Fix host linking**

```powershell
.\tools\setup-windows.ps1
```

Expect (the version in the path varies):

```text
setup-windows: wrote C:\Development\Remit\.cargo\local.toml
setup-windows: LIB = C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207\lib\x64
setup-windows: Rust links Windows programs now.
```

If PowerShell refuses to run the script, run `pwsh -ExecutionPolicy Bypass -File tools\setup-windows.ps1` instead. That changes the policy for this one command only.

If Visual Studio Build Tools is updated later and `LNK1104` comes back, run the script again.

- [ ] **Step 5: Run the host tests, confirm they pass**

```powershell
cargo test --package kcore
```

Expect: `test result: ok. 0 passed; 0 failed`. There are no tests yet; this proves that Rust compiles, links and runs a program.

- [ ] **Step 6: Add the licenses**

`LICENSE-MIT`:

```text
MIT License

Copyright (c) 2026 Remit contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

The Apache license is long, so download the official text:

```powershell
Invoke-WebRequest -Uri https://www.apache.org/licenses/LICENSE-2.0.txt -OutFile LICENSE-APACHE
```

```powershell
(Get-FileHash LICENSE-APACHE -Algorithm SHA256).Hash.ToLower()
```

Expect: `cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30`. Any other value means the download is not the license text; delete the file and find out why.

- [ ] **Step 7: Commit the setup**

```powershell
git add -A
```

```powershell
git status --short
```

Expect exactly these, each marked `A`: `.cargo/config.toml`, `.gitattributes`, `.gitignore`, `Cargo.lock`, `Cargo.toml`, `LICENSE-APACHE`, `LICENSE-MIT`, `crates/kcore/Cargo.toml`, `crates/kcore/src/lib.rs`, `rust-toolchain.toml`, `tools/setup-windows.ps1`.

```powershell
git commit -m "chore: set up cargo workspace, toolchain pin and licenses"
```

- [ ] **Step 8: Write the failing tests**

Replace `crates/kcore/src/lib.rs`:

```rust
//! Kernel logic that does not touch hardware, so it can be tested on the host
//! with `cargo test --package kcore`.

#![cfg_attr(not(test), no_std)]

pub mod frames;
```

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

- [ ] **Step 9: Run them, confirm they fail**

```powershell
cargo test --package kcore
```

Expect: FAIL to compile, with ``error[E0433]: cannot find type `FrameAllocator` in this scope`` and ``error[E0425]: cannot find value `FRAME_SIZE` in this scope``.

- [ ] **Step 10: Implement the allocator**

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

- [ ] **Step 11: Run the tests, confirm they pass**

```powershell
cargo test --package kcore
```

Expect: `test result: ok. 7 passed; 0 failed`.

- [ ] **Step 12: Format and check for warnings**

```powershell
cargo fmt --all
```

```powershell
cargo clippy --all-targets -- -D warnings
```

Expect: the last line starts with `Finished`, and no line starts with `warning` or `error`.

- [ ] **Step 13: Commit**

```powershell
git add -A
```

```powershell
git status --short
```

Expect: `M  crates/kcore/src/lib.rs` and `A  crates/kcore/src/frames.rs`.

```powershell
git commit -m "feat(kcore): add physical frame allocator"
```

---

### Task 2: Build tool and a kernel that boots

This task produces the first bootable kernel and the tool that boots it. The machine starts UEFI firmware, the firmware starts Limine from the boot disk, and Limine loads the kernel and jumps to `kmain`. The kernel writes `remit: ready` to the serial port, which QEMU shows in the terminal.

**Files:**
- Modify: `Cargo.toml`
- Modify: `.cargo/config.toml`
- Create: `boot/limine.conf`
- Create: `tools/qemu/Dockerfile`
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
- Consumes: the workspace and `.cargo/config.toml` from Task 1.
- Produces, as commands:
  - `cargo xtask build` builds the kernel and the boot folder `target/esp`
  - `cargo xtask run` boots it and prints the serial output until Ctrl+C
  - `cargo xtask test` runs the `kcore` tests, then boots a kernel built with `--features selftest`; it passes when QEMU exits with status 33
  - `cargo xtask lint` checks formatting, then runs clippy with warnings as errors on the host crates and on the kernel with and without `selftest`; it ends with `xtask: lint passed`
  - Environment overrides: `REMIT_QEMU` (path to a QEMU, or `docker` to force the container), `REMIT_OVMF_CODE` and `REMIT_OVMF_VARS` (firmware files for a local QEMU)
  - The Docker image `remit-qemu:1` and the container name `remit-qemu`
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
license = "MIT OR Apache-2.0"
repository = "https://github.com/m-de-graaff/remit"
publish = false
```

Replace `.cargo/config.toml`:

```toml
# Machine-specific settings, written by tools/setup-windows.ps1. Not committed.
include = [{ path = "local.toml", optional = true }]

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

`tools/qemu/Dockerfile`:

```dockerfile
# QEMU and UEFI firmware for `cargo xtask run` and `cargo xtask test` on
# machines without a working QEMU. xtask builds this image on first use.
FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install --yes --no-install-recommends qemu-system-x86 ovmf \
    && rm -rf /var/lib/apt/lists/*
```

`xtask/Cargo.toml`:

```toml
[package]
name = "xtask"
version.workspace = true
edition.workspace = true
license.workspace = true
repository.workspace = true
publish.workspace = true
```

`xtask/src/main.rs`:

```rust
//! Build tool for Remit: `cargo xtask <build|run|test|lint>`.
//!
//! Builds the kernel for bare metal, lays out a boot disk folder with the
//! Limine bootloader, and boots it in QEMU. QEMU runs from this machine when a
//! working one is on `PATH`, and from a Docker container otherwise.

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const LIMINE_REPO: &str = "https://github.com/limine-bootloader/limine";
const LIMINE_VERSION: &str = "v11.4.1";
/// The commit that the tag `v11.4.1-binary` names.
const LIMINE_COMMIT: &str = "5be26a73d7b7b4d4477d18be94e1d16e615adf56";
const KERNEL_TARGET: &str = "x86_64-unknown-none";

/// Built from `tools/qemu/Dockerfile`. Raise the number when that file changes.
const QEMU_IMAGE: &str = "remit-qemu:1";
const QEMU_CONTAINER: &str = "remit-qemu";
/// The container carries the id of the `cargo xtask` process that started it.
const OWNER_LABEL: &str = "remit.owner";
const OWNER_FORMAT: &str = "{{index .Config.Labels \"remit.owner\"}}";
const DOCKER_OVMF_CODE: &str = "/usr/share/OVMF/OVMF_CODE_4M.fd";
const DOCKER_OVMF_VARS: &str = "/usr/share/OVMF/OVMF_VARS_4M.fd";

/// The kernel writes 0x10 (pass) or 0x11 (fail) to the debug-exit port, and
/// QEMU exits with `(value << 1) | 1`.
const QEMU_TEST_PASSED: i32 = 33;
const QEMU_TEST_FAILED: i32 = 35;
const TEST_TIMEOUT: Duration = Duration::from_secs(120);
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

type Result<T> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let task = env::args().nth(1).unwrap_or_default();
    let result = match task.as_str() {
        "build" => build_image(false).map(|_| ()),
        "run" => run(),
        "test" => test(),
        "lint" => lint(),
        _ => Err("usage: cargo xtask <build|run|test|lint>".to_string()),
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

/// Runs a command with no input or output. True when it exits successfully.
fn quiet(command: &mut Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Calls `each` with every line of `stream` until the stream ends. Bytes that
/// are not UTF-8 are replaced, so odd output never ends the reading early.
fn for_each_line(stream: impl Read, mut each: impl FnMut(&str)) {
    let mut reader = BufReader::new(stream);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        match reader.read_until(b'\n', &mut bytes) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let line = String::from_utf8_lossy(&bytes);
        each(line.trim_end_matches(['\r', '\n']));
    }
}

/// Where cargo puts what it builds: `CARGO_TARGET_DIR` when set, else `target`.
fn target_dir() -> PathBuf {
    match env::var_os("CARGO_TARGET_DIR") {
        // A relative path counts from the root, where every cargo command runs.
        Some(dir) => root().join(dir),
        None => root().join("target"),
    }
}

/// True when a process with this id is running on this machine.
fn process_alive(pid: u32) -> bool {
    if cfg!(windows) {
        Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains(&pid.to_string()))
    } else {
        quiet(Command::new("kill").args(["-0", &pid.to_string()]))
    }
}

/// Runs a cargo command that compiles the kernel and its dependencies.
///
/// On some Windows PCs the build script of the `rustversion` crate crashes at
/// random with STATUS_ACCESS_VIOLATION the first time it runs. Cargo keeps
/// what it has built, so a second try gets past it. That one crash is retried
/// once, out loud. Every other failure is reported as it is.
fn kernel_cargo(args: &[&str], what: &str) -> Result<()> {
    for attempt in 1..=2 {
        let mut child = cargo()
            .args(args)
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("could not start {what}: {error}"))?;
        let stderr = child.stderr.take().expect("stderr was piped");
        let mut build_script_crashed = false;
        for_each_line(stderr, |line| {
            eprintln!("{line}");
            build_script_crashed |=
                line.contains("build-script-build") && line.contains("STATUS_ACCESS_VIOLATION");
        });
        let status = child
            .wait()
            .map_err(|error| format!("waiting for {what}: {error}"))?;
        if status.success() {
            return Ok(());
        }
        if attempt == 2 || !build_script_crashed {
            return Err(format!("{what} failed ({status})"));
        }
        eprintln!("xtask: a build script crashed with STATUS_ACCESS_VIOLATION; trying once more");
    }
    unreachable!("the second attempt always returns")
}

/// Builds the kernel and returns the boot disk folder, relative to the root.
fn build_image(selftest: bool) -> Result<PathBuf> {
    let mut build = vec!["build", "--release", "--package", "remit-kernel"];
    build.extend(["--target", KERNEL_TARGET]);
    if selftest {
        build.extend(["--features", "selftest"]);
    }
    kernel_cargo(&build, "kernel build")?;

    let root = root();
    let limine = fetch_limine()?;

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
        target_dir()
            .join(KERNEL_TARGET)
            .join("release/remit-kernel"),
        root.join(&esp).join("remit-kernel"),
    )?;
    Ok(esp)
}

/// Fetches the Limine binaries into `target/limine`, once, and returns the folder.
fn fetch_limine() -> Result<PathBuf> {
    let limine = root().join("target/limine");
    // The commit that is checked out there now, so that a changed
    // LIMINE_COMMIT is fetched and an old copy is not reused.
    let fetched = Command::new("git")
        .arg("-C")
        .arg(&limine)
        .args(["rev-parse", "HEAD"])
        .stderr(Stdio::null())
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string());
    if limine.join("BOOTX64.EFI").exists() && fetched.is_ok_and(|commit| commit == LIMINE_COMMIT) {
        return Ok(limine);
    }
    println!("xtask: fetching Limine {LIMINE_VERSION}");
    let _ = fs::remove_dir_all(&limine);
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        command.arg("-C").arg(&limine).args(args);
        command
    };
    check(
        Command::new("git").args(["init", "--quiet"]).arg(&limine),
        "git init for Limine",
    )?;
    // Fetching by commit, not by tag, means a moved tag cannot change what
    // the kernel is booted with.
    check(
        &mut git(&[
            "fetch",
            "--quiet",
            "--depth",
            "1",
            LIMINE_REPO,
            LIMINE_COMMIT,
        ]),
        "git fetch of Limine",
    )?;
    check(
        &mut git(&[
            "-c",
            "advice.detachedHead=false",
            "checkout",
            "--quiet",
            "FETCH_HEAD",
        ]),
        "git checkout of Limine",
    )?;
    Ok(limine)
}

/// Where QEMU runs.
enum Qemu {
    /// A QEMU on this machine, with its UEFI firmware files.
    Native {
        program: PathBuf,
        code: PathBuf,
        vars: PathBuf,
    },
    /// The `remit-qemu` Docker image, which carries QEMU and the firmware.
    Docker,
}

fn find_qemu() -> Result<Qemu> {
    match env::var_os("REMIT_QEMU") {
        Some(choice) if choice == "docker" => return docker_qemu(),
        Some(path) => {
            let program = PathBuf::from(path);
            if !starts(&program) {
                return Err(format!(
                    "REMIT_QEMU names {}, which does not start",
                    program.display()
                ));
            }
            return native_qemu(program);
        }
        None => {}
    }
    if let Some(program) = find_on_path("qemu-system-x86_64") {
        if starts(&program) {
            return native_qemu(program);
        }
        println!(
            "xtask: {} does not start; using Docker instead",
            program.display()
        );
    }
    docker_qemu()
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", env::consts::EXE_SUFFIX);
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(&file))
        .find(|candidate| candidate.is_file())
}

/// True when `program --version` exits successfully within a few seconds.
/// A broken QEMU install can wait forever behind an error dialog, so this
/// never waits without a limit.
fn starts(program: &Path) -> bool {
    let spawned = Command::new(program)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = spawned else {
        return false;
    };
    let deadline = Instant::now() + PROBE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// UEFI firmware for a QEMU on this machine: the read-only code image and the
/// template for the variable store.
fn native_qemu(program: PathBuf) -> Result<Qemu> {
    if let (Some(code), Some(vars)) = (
        env::var_os("REMIT_OVMF_CODE"),
        env::var_os("REMIT_OVMF_VARS"),
    ) {
        return Ok(Qemu::Native {
            program,
            code: PathBuf::from(code),
            vars: PathBuf::from(vars),
        });
    }
    let mut candidates = vec![
        // Debian and Ubuntu, package `ovmf`.
        (
            PathBuf::from("/usr/share/OVMF/OVMF_CODE_4M.fd"),
            PathBuf::from("/usr/share/OVMF/OVMF_VARS_4M.fd"),
        ),
        // Firmware that QEMU installs itself on Linux and macOS.
        (
            PathBuf::from("/usr/share/qemu/edk2-x86_64-code.fd"),
            PathBuf::from("/usr/share/qemu/edk2-i386-vars.fd"),
        ),
    ];
    // The Windows installer puts the firmware in `share` beside the program.
    if let Some(dir) = program.parent() {
        candidates.insert(
            0,
            (
                dir.join("share/edk2-x86_64-code.fd"),
                dir.join("share/edk2-i386-vars.fd"),
            ),
        );
    }
    let (code, vars) = candidates
        .into_iter()
        .find(|(code, vars)| code.is_file() && vars.is_file())
        .ok_or_else(|| {
            "UEFI firmware not found: set REMIT_OVMF_CODE and REMIT_OVMF_VARS".to_string()
        })?;
    Ok(Qemu::Native {
        program,
        code,
        vars,
    })
}

fn docker() -> Command {
    Command::new("docker")
}

/// Makes sure Docker is running and the QEMU image exists.
fn docker_qemu() -> Result<Qemu> {
    if !quiet(docker().arg("info")) {
        return Err(
            "no working QEMU on PATH and Docker is not running: start Docker Desktop, \
             or install QEMU and set REMIT_QEMU to its path"
                .to_string(),
        );
    }
    if !quiet(docker().args(["image", "inspect", QEMU_IMAGE])) {
        println!("xtask: building Docker image {QEMU_IMAGE} (first run only)");
        check(
            docker()
                .args(["build", "--quiet", "--tag", QEMU_IMAGE])
                .arg(root().join("tools/qemu")),
            "docker build",
        )?;
    }
    // A container left by an interrupted run would block the name. One whose
    // `cargo xtask` is still running belongs to a boot in progress.
    let owner = docker()
        .args(["inspect", "--format", OWNER_FORMAT, QEMU_CONTAINER])
        .stderr(Stdio::null())
        .output()
        .ok()
        .and_then(|output| String::from_utf8_lossy(&output.stdout).trim().parse().ok());
    if let Some(pid) = owner
        && process_alive(pid)
    {
        return Err(format!(
            "another cargo xtask boot is running (process {pid}): wait for it or stop it"
        ));
    }
    quiet(docker().args(["rm", "--force", QEMU_CONTAINER]));
    Ok(Qemu::Docker)
}

/// The QEMU command line that boots the folder `esp` as a disk.
fn qemu_command(qemu: &Qemu, esp: &Path) -> Command {
    let (mut command, code, vars, disk) = match qemu {
        Qemu::Native {
            program,
            code,
            vars,
        } => {
            let mut command = Command::new(program);
            // A relative disk path keeps the `C:` of a Windows path out of
            // the `fat:` option, where a colon separates fields.
            command.current_dir(root());
            (
                command,
                code.display().to_string(),
                vars.display().to_string(),
                esp.to_string_lossy().replace('\\', "/"),
            )
        }
        Qemu::Docker => {
            let mut command = docker();
            command.args(["run", "--rm", "--init", "--name", QEMU_CONTAINER]);
            command
                .arg("--label")
                .arg(format!("{OWNER_LABEL}={}", std::process::id()));
            command
                .arg("--volume")
                .arg(format!("{}:/esp:ro", root().join(esp).display()));
            command.args([QEMU_IMAGE, "qemu-system-x86_64"]);
            (
                command,
                DOCKER_OVMF_CODE.to_string(),
                DOCKER_OVMF_VARS.to_string(),
                "/esp".to_string(),
            )
        }
    };
    // Software emulation everywhere, so a test behaves the same on every machine.
    command.args([
        "-machine", "q35", "-accel", "tcg", "-cpu", "max", "-m", "256M",
    ]);
    command
        .arg("-drive")
        .arg(format!("if=pflash,format=raw,readonly=on,file={code}"));
    // The firmware writes to its variable store. `snapshot=on` sends those
    // writes to a temporary file, so every boot starts from the template.
    command
        .arg("-drive")
        .arg(format!("if=pflash,format=raw,snapshot=on,file={vars}"));
    // QEMU presents the folder as a FAT disk.
    command
        .arg("-drive")
        .arg(format!("format=raw,file=fat:rw:{disk}"));
    command.args(["-nic", "none", "-display", "none", "-no-reboot"]);
    command.args(["-serial", "stdio"]);
    command.args(["-device", "isa-debug-exit,iobase=0xf4,iosize=0x04"]);
    command
}

/// Boots the disk folder, echoes the kernel's serial output, and returns
/// QEMU's exit status. `None` means the timeout hit and QEMU was stopped.
fn boot(esp: &Path, timeout: Option<Duration>) -> Result<Option<i32>> {
    let qemu = find_qemu()?;
    let started = Instant::now();
    let mut child = qemu_command(&qemu, esp)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("could not start QEMU: {error}"))?;

    let stdout = child.stdout.take().expect("stdout was piped");
    let (done, finished) = mpsc::channel();
    let reader = thread::spawn(move || {
        for_each_line(stdout, |line| {
            println!("{line}");
            if line.contains("remit: ready") {
                println!(
                    "xtask: {} ms from starting QEMU to ready",
                    started.elapsed().as_millis()
                );
            }
        });
        let _ = done.send(());
    });

    let timed_out = match timeout {
        None => finished.recv().is_err(),
        Some(limit) => finished.recv_timeout(limit).is_err(),
    };
    if timed_out {
        if matches!(qemu, Qemu::Docker) {
            // Killing the `docker run` client would leave the container running.
            quiet(docker().args(["kill", QEMU_CONTAINER]));
        }
        let _ = child.kill();
    }
    let status = child
        .wait()
        .map_err(|error| format!("waiting for QEMU: {error}"))?;
    // Let the reader print what was still in the pipe.
    let _ = reader.join();
    Ok(if timed_out { None } else { status.code() })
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
        Some(QEMU_TEST_FAILED) => Err("kernel self-tests failed (the kernel panicked)".to_string()),
        Some(0) => Err(
            "kernel self-tests failed: the machine reset before the kernel reported a result \
             (QEMU exit status 0). A fault the kernel could not handle does this"
                .to_string(),
        ),
        // The kernel can only end QEMU with the two statuses above.
        Some(code) => Err(format!(
            "QEMU or Docker failed before the kernel reported a result (exit status {code}). \
             This is not a self-test result; its own error is in the lines above"
        )),
        None => Err(format!(
            "kernel self-tests timed out after {} s",
            TEST_TIMEOUT.as_secs()
        )),
    }
}

/// Formatting and warnings, for every crate. The kernel is checked for its
/// own target, with and without the self-tests.
fn lint() -> Result<()> {
    check(
        cargo().args(["fmt", "--all", "--", "--check"]),
        "format check (run `cargo fmt --all` to fix)",
    )?;
    check(
        cargo().args(["clippy", "--all-targets", "--", "-D", "warnings"]),
        "clippy on the host crates",
    )?;
    for features in [&[][..], &["--features", "selftest"][..]] {
        let mut clippy = vec!["clippy", "--release", "--package", "remit-kernel"];
        clippy.extend(["--target", KERNEL_TARGET]);
        clippy.extend(features);
        clippy.extend(["--", "-D", "warnings"]);
        kernel_cargo(&clippy, "clippy on the kernel")?;
    }
    println!("xtask: lint passed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn for_each_line_reads_past_bytes_that_are_not_utf8() {
        let mut lines = Vec::new();
        for_each_line(&b"first\r\nbad \xff byte\nlast"[..], |line| {
            lines.push(line.to_string())
        });
        assert_eq!(lines, ["first", "bad \u{fffd} byte", "last"]);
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
license = "MIT OR Apache-2.0"
repository = "https://github.com/m-de-graaff/remit"
publish = false

# The kernel cannot unwind. Setting this for every crate also lets
# `cargo check --workspace`, which editors run, check the kernel on the host.
[profile.dev]
panic = "abort"

[profile.release]
panic = "abort"
```

`kernel/Cargo.toml`:

```toml
[package]
name = "remit-kernel"
version.workspace = true
edition.workspace = true
license.workspace = true
repository.workspace = true
publish.workspace = true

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

This is the first kernel build and the first boot, so it also downloads crates, fetches Limine and builds the Docker image. Allow two minutes.

Expect, after the `kcore` test results and the firmware lines:

```text
xtask: kernel self-tests passed
```

The test kernel prints nothing of its own yet; it boots and tells QEMU to exit.

If the build prints `xtask: a build script crashed with STATUS_ACCESS_VIOLATION; trying once more` and then carries on, that is the known crash from "This PC". If the build fails with `STATUS_ACCESS_VIOLATION` twice in a row, run the command again; anything else is a real error.

If it prints `xtask: kernel self-tests timed out after 120 s`, QEMU started and the kernel never reached its exit.

- [ ] **Step 6: Boot the normal kernel**

```powershell
cargo xtask run
```

Expect, after the firmware lines (the number varies):

```text
remit: ready
xtask: 6589 ms from starting QEMU to ready
```

Stop it with Ctrl+C. If the terminal was closed instead, the container keeps running until the next `cargo xtask run` or `cargo xtask test`, or until `docker rm --force remit-qemu`.

- [ ] **Step 7: Format and lint**

```powershell
cargo fmt --all
```

```powershell
cargo xtask lint
```

Expect: the last line is `xtask: lint passed`.

- [ ] **Step 8: Commit**

```powershell
git add -A
```

```powershell
git status --short
```

Expect: `M` for `.cargo/config.toml`, `Cargo.lock` and `Cargo.toml`, and `A` for the twelve files this task creates.

```powershell
git commit -m "feat: add bootable kernel skeleton and xtask build tool"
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
    // `black_box` hides the 1 from the compiler, so the sum is worked out
    // when the test runs and not while the kernel is built.
    assert_eq!(core::hint::black_box(1) + 1, 3);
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
KERNEL PANIC: panicked at kernel\src\selftest.rs:21:5:
assertion `left == right` failed
  left: 2
 right: 3
xtask: kernel self-tests failed (the kernel panicked)
```

The path in the panic line has `\` when the kernel was built on Windows and `/` when it was built on Linux.

- [ ] **Step 3: Make the test correct**

In `kernel/src/selftest.rs`, change the `3` to a `2`, so the function reads:

```rust
fn runner_reports_results() {
    // `black_box` hides the 1 from the compiler, so the sum is worked out
    // when the test runs and not while the kernel is built.
    assert_eq!(core::hint::black_box(1) + 1, 2);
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

- [ ] **Step 5: Format and lint**

```powershell
cargo fmt --all
```

```powershell
cargo xtask lint
```

Expect: the last line is `xtask: lint passed`.

- [ ] **Step 6: Commit**

```powershell
git add -A
```

```powershell
git status --short
```

Expect: `A  kernel/src/selftest.rs` and `M  kernel/src/main.rs`.

```powershell
git commit -m "feat(kernel): add in-kernel self-test runner"
```

---

### Task 4: Continuous integration on GitHub Actions

Until now every boot ran in Docker on this PC. This task makes GitHub run the same two commands, `cargo xtask lint` and `cargo xtask test`, on a fresh Ubuntu machine with its own QEMU, each time the pull request gets new commits. From here on a task is finished when that run is green.

This is the one task whose results could not be observed while the plan was written. Its commands were rehearsed in an `ubuntu:24.04` container; the workflow file and the `gh` outputs were not.

**Files:**
- Create: `.github/workflows/ci.yml`
- Test: the check named `Lint, host tests and boot test` on the pull request

**Interfaces:**
- Consumes: `cargo xtask lint` and `cargo xtask test` from Task 2; the branch `feature/k1-kernel-boot` with the commits of Tasks 1 to 3.
- Produces:
  - A draft pull request from `feature/k1-kernel-boot` into `main`
  - The workflow `CI`, with one job named `Lint, host tests and boot test`, which runs on pull requests and on pushes to `main`
  - The command later tasks end with: `gh pr checks --watch`

- [ ] **Step 1: Push the branch and open a draft pull request**

Show the author the branch name, the four commit messages (`git log --oneline main..HEAD`) and the pull request text below, and wait for a yes.

```powershell
git push --set-upstream origin feature/k1-kernel-boot
```

```powershell
$body = @'
Changes

* Add the cargo workspace, the Rust 1.97.1 pin, licenses and a Windows link fix.
* Add the physical frame allocator in kcore, tested on the host.
* Add a kernel that boots under Limine and prints "remit: ready".
* Add cargo xtask build, run, test and lint, with QEMU in Docker as fallback.
* Add the in-kernel self-test runner.

Tested

* Host tests on Windows: tested.
* Boot and self-tests in QEMU 10.0.13 via Docker on Windows: tested.
* GitHub Actions: not tested.
'@
gh pr create --draft --base main --head feature/k1-kernel-boot --title "feat: boot the K1 kernel in QEMU" --body $body
```

Expect: a URL of the form `https://github.com/m-de-graaff/remit/pull/<number>`.

- [ ] **Step 2: Look at the pull request's checks, confirm there are none**

```powershell
gh pr checks
```

Expect: `no checks reported on the 'feature/k1-kernel-boot' branch`, and a non-zero exit code.

- [ ] **Step 3: Add the workflow**

`.github/workflows/ci.yml`:

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:

permissions:
  contents: read

concurrency:
  group: ci-${{ github.ref }}
  cancel-in-progress: true

jobs:
  test:
    name: Lint, host tests and boot test
    runs-on: ubuntu-24.04
    timeout-minutes: 15
    steps:
      - name: Check out the code
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1

      - name: Install the Rust version pinned in rust-toolchain.toml
        run: rustup toolchain install

      - name: Install QEMU and UEFI firmware
        run: |
          sudo apt-get update
          sudo apt-get install --yes --no-install-recommends qemu-system-x86 ovmf

      - name: Show tool versions
        run: |
          rustc --version
          qemu-system-x86_64 --version

      - name: Lint
        run: cargo xtask lint

      - name: Host tests and kernel boot test
        run: cargo xtask test
```

`actions/checkout` is pinned to the commit behind its `v7.0.1` tag, because a tag can be moved and a commit cannot. `ubuntu-24.04` comes with rustup, git and a C linker.

- [ ] **Step 4: Commit and push**

```powershell
git add -A
```

```powershell
git status --short
```

Expect: `A  .github/workflows/ci.yml`.

```powershell
git commit -m "ci: run lint, host tests and the boot test on GitHub Actions"
```

```powershell
git push
```

- [ ] **Step 5: Watch the run, confirm it passes**

```powershell
gh pr checks --watch
```

Expect, after a few minutes (the time on GitHub was not measured): a line with `Lint, host tests and boot test` and `pass`, and exit code 0.

If it fails, read the log of the failed step:

```powershell
gh run view --log-failed
```

Fix the cause on this branch, commit with a `ci:` or `fix:` message, push, and watch again. Do not go on to Task 5 with a red check.

---

### Task 5: CPU tables and exception handling

When the CPU hits a fault (a bad memory access, an invalid instruction) it looks up a handler in the interrupt descriptor table (IDT). Without one, any fault resets the machine with no message. This task installs the kernel's own segment table (GDT) and a handler for all 32 CPU exceptions that prints what happened.

The stubs are written in assembly inside `naked` functions, because stable Rust has no interrupt calling convention.

**Files:**
- Modify: `kernel/src/selftest.rs`
- Create: `kernel/src/cpu/gdt.rs`
- Create: `kernel/src/cpu/idt.rs`
- Modify: `kernel/src/cpu/mod.rs`
- Modify: `kernel/src/main.rs`
- Test: `cargo xtask test`

**Interfaces:**
- Consumes: `kprint!`, `kprintln!`, `qemu::exit`, `cpu::halt` from Task 2; the `TESTS` list from Task 3; `gh pr checks --watch` from Task 4.
- Produces:
  - `cpu::init()` (calls `gdt::init()` then `idt::init()`)
  - `cpu::gdt::kernel_code_selector() -> u16`
  - `cpu::idt::TrapFrame` (`#[repr(C)]`, 22 `u64` fields: saved registers, `vector`, `error`, then `rip`, `cs`, `rflags`, `rsp`, `ss`)
  - `cpu::idt::breakpoint_count() -> u64`, only with the `selftest` feature
  - Panic text for faults: `page fault accessing 0x... (error 0x...) at rip 0x...` and `cpu exception N (error 0x...) at rip 0x...`
  - Self-tests `cpu::idt::tests::breakpoint_returns` and `cpu::idt::tests::trap_frame_matches_the_stub_pushes`

- [ ] **Step 1: Write the failing tests**

Replace `kernel/src/selftest.rs`:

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

The placeholder test from Task 3 goes; the first real tests take its place.

- [ ] **Step 2: Run it, confirm it fails**

```powershell
cargo xtask test
```

Expect: FAIL to compile, with:

```text
error[E0433]: cannot find `idt` in `cpu`
error: could not compile `remit-kernel` (bin "remit-kernel") due to 2 previous errors
xtask: kernel build failed (exit code: 101)
```

- [ ] **Step 3: Add the segment table**

`kernel/src/cpu/gdt.rs`:

```rust
//! The kernel's own segment table.
//!
//! Limine's GDT lives in memory the kernel will later reclaim, so the kernel
//! loads its own before it installs interrupt handlers.

use spin::Once;
use x86_64::instructions::segmentation::{CS, DS, ES, SS, Segment};
use x86_64::structures::gdt::{Descriptor, GlobalDescriptorTable, SegmentSelector};

struct Selectors {
    code: SegmentSelector,
    data: SegmentSelector,
}

static GDT: Once<(GlobalDescriptorTable, Selectors)> = Once::new();

pub fn init() {
    let (gdt, selectors) = GDT.call_once(|| {
        let mut gdt = GlobalDescriptorTable::new();
        let code = gdt.append(Descriptor::kernel_code_segment());
        let data = gdt.append(Descriptor::kernel_data_segment());
        (gdt, Selectors { code, data })
    });

    gdt.load();
    // SAFETY: the selectors index the table that was just loaded.
    unsafe {
        CS::set_reg(selectors.code);
        SS::set_reg(selectors.data);
        DS::set_reg(selectors.data);
        ES::set_reg(selectors.data);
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

    fn new(handler: u64, selector: u16) -> Gate {
        Gate {
            offset_low: handler as u16,
            selector,
            ist: 0, // stay on the stack that was in use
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
            idt[vector as usize] = Gate::new(stub as usize as u64, selector);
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

- [ ] **Step 7: Format and lint**

```powershell
cargo fmt --all
```

```powershell
cargo xtask lint
```

Expect: the last line is `xtask: lint passed`.

- [ ] **Step 8: Commit, push and watch CI**

```powershell
git add -A
```

```powershell
git status --short
```

Expect: `A` for `kernel/src/cpu/gdt.rs` and `kernel/src/cpu/idt.rs`, and `M` for `kernel/src/cpu/mod.rs`, `kernel/src/main.rs` and `kernel/src/selftest.rs`.

```powershell
git commit -m "feat(kernel): add GDT, IDT and CPU exception handling"
```

```powershell
git push
```

```powershell
gh pr checks --watch
```

Expect: `Lint, host tests and boot test` with `pass`.

---

### Task 6: A stack of its own for double faults

A double fault happens when the CPU fails to start an exception handler. The usual cause is a broken stack: the CPU wants to push the fault's details, and the push itself faults. A double-fault handler that uses the same stack fails the same way, and then the CPU resets the machine with no message at all (a triple fault).

The fix is a task state segment (TSS). It holds a table of known-good stack addresses, the interrupt stack table (IST). An IDT gate can name a slot in that table, and the CPU then switches to that stack before it does anything else.

The test in this task breaks the stack on purpose. It first shows the reset, then the fix.

**Files:**
- Modify: `kernel/src/cpu/gdt.rs`
- Modify: `kernel/src/cpu/idt.rs`
- Modify: `kernel/src/selftest.rs`
- Test: `cargo xtask test`

**Interfaces:**
- Consumes: `cpu::gdt`, `cpu::idt` and the `TrapFrame` from Task 5; the `TESTS` list from Task 3.
- Produces:
  - `cpu::gdt::DOUBLE_FAULT_IST: u8 = 1`
  - `cpu::gdt::double_fault_stack() -> core::ops::Range<u64>`, only with the `selftest` feature
  - Panic text `double fault at rip 0x... with rsp 0x...`
  - Self-test `cpu::idt::tests::double_fault_runs_on_its_own_stack`

- [ ] **Step 1: Add the task state segment and the spare stack**

Replace `kernel/src/cpu/gdt.rs`:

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

/// The addresses the double-fault stack covers.
#[cfg(feature = "selftest")]
pub fn double_fault_stack() -> core::ops::Range<u64> {
    let bottom = (&raw const DOUBLE_FAULT_STACK) as u64;
    bottom..bottom + DOUBLE_FAULT_STACK_SIZE as u64
}

/// The selector every interrupt gate must name.
pub fn kernel_code_selector() -> u16 {
    GDT.get().expect("gdt::init has not run").1.code.0
}
```

- [ ] **Step 2: Write the failing test**

Compared with Task 5, the interrupt table code gains the double-fault panic, a way for the test to resume after the fault it causes, and the test itself. `Gate::new` takes the stack slot as a third argument, and for now every gate passes 0.

Replace `kernel/src/cpu/idt.rs`:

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
    // The double-fault self-test causes one on purpose and resumes after it.
    #[cfg(feature = "selftest")]
    if frame.vector == DOUBLE_FAULT && tests::resume_after_expected_double_fault(frame) {
        return;
    }
    match frame.vector {
        BREAKPOINT => {
            BREAKPOINTS.fetch_add(1, Ordering::Relaxed);
        }
        DOUBLE_FAULT => panic!(
            "double fault at rip {:#x} with rsp {:#x}",
            frame.rip, frame.rsp
        ),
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
            // 0: the handler runs on whatever stack was in use.
            idt[vector as usize] = Gate::new(stub as usize as u64, selector, 0);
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
    use core::sync::atomic::AtomicBool;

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

    static EXPECTING_DOUBLE_FAULT: AtomicBool = AtomicBool::new(false);
    static RESUME_RIP: AtomicU64 = AtomicU64::new(0);
    static RESUME_RSP: AtomicU64 = AtomicU64::new(0);
    static DOUBLE_FAULT_FRAME: AtomicU64 = AtomicU64::new(0);

    /// Called by `trap_dispatch` on a double fault. When the test below
    /// caused it, records where the handler's stack is and sends the CPU
    /// back to the test. Returns false for any other double fault.
    pub(super) fn resume_after_expected_double_fault(frame: &mut TrapFrame) -> bool {
        if !EXPECTING_DOUBLE_FAULT.swap(false, Ordering::Relaxed) {
            return false;
        }
        DOUBLE_FAULT_FRAME.store(frame as *const TrapFrame as u64, Ordering::Relaxed);
        frame.rip = RESUME_RIP.load(Ordering::Relaxed);
        frame.rsp = RESUME_RSP.load(Ordering::Relaxed);
        true
    }

    /// Points the stack at unmapped memory and pushes. The push page-faults,
    /// the CPU cannot push the page fault's frame either, and that makes a
    /// double fault. Only a handler with its own stack can run from there.
    pub fn double_fault_runs_on_its_own_stack() {
        // A valid address that neither Limine nor the kernel maps.
        const UNMAPPED: u64 = 0xffff_e000_0000_1000;

        EXPECTING_DOUBLE_FAULT.store(true, Ordering::Relaxed);
        // SAFETY: the double-fault handler puts `rsp` back and resumes at
        // label 2 with every other register as it was at the `push`.
        unsafe {
            asm!(
                "lea {scratch}, [rip + 2f]",
                "mov [rip + {resume_rip}], {scratch}",
                "mov [rip + {resume_rsp}], rsp",
                "mov rsp, {unmapped}",
                "push rax",
                "2:",
                scratch = out(reg) _,
                unmapped = in(reg) UNMAPPED,
                resume_rip = sym RESUME_RIP,
                resume_rsp = sym RESUME_RSP,
            );
        }
        assert!(
            !EXPECTING_DOUBLE_FAULT.load(Ordering::Relaxed),
            "the push did not cause a double fault"
        );

        let frame = DOUBLE_FAULT_FRAME.load(Ordering::Relaxed);
        let stack = gdt::double_fault_stack();
        assert!(
            stack.contains(&frame),
            "double-fault handler ran at {frame:#x}, outside its stack {stack:#x?}"
        );
    }
}
```

Replace `kernel/src/selftest.rs`:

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
    Test {
        name: "cpu: double fault runs on its own stack",
        run: cpu::idt::tests::double_fault_runs_on_its_own_stack,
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

- [ ] **Step 3: Run it, confirm the machine resets**

```powershell
cargo xtask test
```

Expect: FAIL, ending with:

```text
selftest: running 3 tests
selftest: cpu: breakpoint returns ... ok
selftest: cpu: trap frame matches the stub pushes ... ok
selftest: cpu: double fault runs on its own stack ... 
xtask: kernel self-tests failed: the machine reset before the kernel reported a result (QEMU exit status 0). A fault the kernel could not handle does this
```

The test's line has no `ok` and there is no panic message. The double-fault handler never ran, because the CPU tried to start it on the broken stack. QEMU was started with `-no-reboot`, so it exits where a real machine would restart.

- [ ] **Step 4: Give the double-fault gate its stack**

In `kernel/src/cpu/idt.rs`, in `init`, find this loop:

```rust
        for &(vector, stub) in STUBS {
            // 0: the handler runs on whatever stack was in use.
            idt[vector as usize] = Gate::new(stub as usize as u64, selector, 0);
        }
```

Change it to:

```rust
        for &(vector, stub) in STUBS {
            let ist = if vector as u64 == DOUBLE_FAULT {
                gdt::DOUBLE_FAULT_IST
            } else {
                0
            };
            idt[vector as usize] = Gate::new(stub as usize as u64, selector, ist);
        }
```

- [ ] **Step 5: Run it, confirm it passes**

```powershell
cargo xtask test
```

Expect:

```text
selftest: running 3 tests
selftest: cpu: breakpoint returns ... ok
selftest: cpu: trap frame matches the stub pushes ... ok
selftest: cpu: double fault runs on its own stack ... ok
selftest: all 3 passed
xtask: kernel self-tests passed
```

- [ ] **Step 6: Format and lint**

```powershell
cargo fmt --all
```

```powershell
cargo xtask lint
```

Expect: the last line is `xtask: lint passed`.

- [ ] **Step 7: Commit, push and watch CI**

```powershell
git add -A
```

```powershell
git status --short
```

Expect: `M` for `kernel/src/cpu/gdt.rs`, `kernel/src/cpu/idt.rs` and `kernel/src/selftest.rs`.

```powershell
git commit -m "feat(kernel): run the double-fault handler on its own stack"
```

```powershell
git push
```

```powershell
gh pr checks --watch
```

Expect: `Lint, host tests and boot test` with `pass`.

---

### Task 7: Memory: frames, page mapping and heap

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
  - `cpu::init()` from Task 5, which must run first so a bad access prints a fault
  - The `TESTS` list from Task 3, with the three `cpu` tests from Tasks 5 and 6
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
        name: "cpu: double fault runs on its own stack",
        run: cpu::idt::tests::double_fault_runs_on_its_own_stack,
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

Expect: FAIL to compile, with:

```text
error[E0432]: unresolved import `crate::mem`
error: could not compile `remit-kernel` (bin "remit-kernel") due to 1 previous error
xtask: kernel build failed (exit code: 101)
```

- [ ] **Step 3: Add the dependencies**

Replace `kernel/Cargo.toml`:

```toml
[package]
name = "remit-kernel"
version.workspace = true
edition.workspace = true
license.workspace = true
repository.workspace = true
publish.workspace = true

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
selftest: running 6 tests
selftest: cpu: breakpoint returns ... ok
selftest: cpu: trap frame matches the stub pushes ... ok
selftest: cpu: double fault runs on its own stack ... ok
selftest: mem: frames are distinct and writable ... ok
selftest: mem: mapped page reaches its frame ... ok
selftest: mem: heap allocates and reuses ... ok
selftest: all 6 passed
xtask: kernel self-tests passed
```

- [ ] **Step 8: Format and lint**

```powershell
cargo fmt --all
```

```powershell
cargo xtask lint
```

Expect: the last line is `xtask: lint passed`.

- [ ] **Step 9: Commit, push and watch CI**

```powershell
git add -A
```

```powershell
git status --short
```

Expect: `A  kernel/src/mem.rs`, and `M` for `Cargo.lock`, `kernel/Cargo.toml`, `kernel/src/limine.rs`, `kernel/src/main.rs` and `kernel/src/selftest.rs`.

```powershell
git commit -m "feat(kernel): add frame allocation, page mapping and heap"
```

```powershell
git push
```

```powershell
gh pr checks --watch
```

Expect: `Lint, host tests and boot test` with `pass`.

---

### Task 8: Boot clock

Fast boot is a goal of the project, so the kernel measures it from the first milestone. The CPU's timestamp counter (TSC) counts ticks since reset. Limine reports the counter's frequency and how long firmware and bootloader took. The kernel reads the counter on entry and again when init is done.

QEMU emulates the CPU in software here, so the times say little about real hardware. They are there to make changes visible.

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
  - `limine::Request<T>` and its `response()` from Task 7
  - `kprintln!` from Task 2; the `TESTS` list from Task 3, with the six tests of Tasks 5 to 7
  - The draft pull request from Task 4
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
//! with `cargo test --package kcore`.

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
        name: "cpu: double fault runs on its own stack",
        run: cpu::idt::tests::double_fault_runs_on_its_own_stack,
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

Expect: FAIL to compile, with:

```text
error[E0432]: unresolved import `crate::time`
error: could not compile `remit-kernel` (bin "remit-kernel") due to 1 previous error
xtask: kernel build failed (exit code: 101)
```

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
boot: kernel ready in 3.612 ms
boot: firmware and bootloader took 3108.433 ms
selftest: running 8 tests
selftest: cpu: breakpoint returns ... ok
selftest: cpu: trap frame matches the stub pushes ... ok
selftest: cpu: double fault runs on its own stack ... ok
selftest: mem: frames are distinct and writable ... ok
selftest: mem: mapped page reaches its frame ... ok
selftest: mem: heap allocates and reuses ... ok
selftest: time: tsc moves forward ... ok
selftest: time: boot clock is running ... ok
selftest: all 8 passed
xtask: kernel self-tests passed
```

- [ ] **Step 11: Boot the normal kernel**

```powershell
cargo xtask run
```

Expect, after the firmware lines (times vary), then stop it with Ctrl+C:

```text
boot: kernel ready in 3.704 ms
boot: firmware and bootloader took 5429.687 ms
remit: ready
xtask: 6589 ms from starting QEMU to ready
```

- [ ] **Step 12: Format and lint**

```powershell
cargo fmt --all
```

```powershell
cargo xtask lint
```

Expect: the last line is `xtask: lint passed`.

- [ ] **Step 13: Commit the boot clock**

```powershell
git add -A
```

```powershell
git status --short
```

Expect: `A` for `crates/kcore/src/time.rs` and `kernel/src/time.rs`, and `M` for `crates/kcore/src/lib.rs`, `kernel/src/limine.rs`, `kernel/src/main.rs` and `kernel/src/selftest.rs`.

```powershell
git commit -m "feat(kernel): report boot time from the TSC"
```

- [ ] **Step 14: Add the README**

`README.md`:

````markdown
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
````

```powershell
git add README.md
```

```powershell
git commit -m "docs: add README with build and run instructions"
```

- [ ] **Step 15: Push and watch CI**

```powershell
git push
```

```powershell
gh pr checks --watch
```

Expect: `Lint, host tests and boot test` with `pass`.

- [ ] **Step 16: Hand the pull request to the author**

Show the author the text below and wait for a yes. Change a "tested" to "not tested" for anything that was not run in this execution of the plan.

```powershell
$body = @'
Changes

* Add the cargo workspace, the Rust 1.97.1 pin, licenses and a Windows link fix.
* Add the physical frame allocator and boot-clock arithmetic in kcore, tested on the host.
* Add a kernel that boots under Limine, handles CPU exceptions, runs its double-fault handler on its own stack, manages frames, pages and a heap, and reports its boot time.
* Add cargo xtask build, run, test and lint, with QEMU in Docker as fallback.
* Add in-kernel self-tests and a GitHub Actions workflow that runs them.

Tested

* Host tests on Windows (12 tests): tested.
* Kernel self-tests in QEMU 10.0.13 via Docker on Windows (8 tests): tested.
* Lint, host tests and kernel self-tests on GitHub Actions (Ubuntu 24.04, QEMU 8.2.2): tested.
* cargo xtask run prints "remit: ready": tested.
* A QEMU installed on Windows, macOS, real hardware: not tested.
'@
gh pr edit --body $body
```

```powershell
gh pr ready
```

Merging the pull request is the author's decision, not a step of this plan.

---

## Done when

- [ ] `cargo xtask test` ends with `selftest: all 8 passed` and `xtask: kernel self-tests passed`.
- [ ] `cargo xtask run` prints both `boot:` lines and `remit: ready`.
- [ ] `cargo xtask lint` ends with `xtask: lint passed`.
- [ ] `gh pr checks` shows `Lint, host tests and boot test` with `pass` for the last commit.
- [ ] `git status --short` prints nothing, and `git log --oneline main..HEAD` shows the ten commits of this plan. The first execution has an eleventh; see "Changed after the first execution".

| K1 requirement | Task |
|---|---|
| Boots in QEMU | 2 |
| Tests run automatically | 1, 2, 3, 4 |
| Handles CPU faults | 5, 6 |
| Manages memory | 1, 7 |
| Reports its boot time | 8 |

## When something goes wrong

| Symptom | Cause | What to do |
|---|---|---|
| `LINK : fatal error LNK1104: cannot open file 'msvcrt.lib'` | Rust found a Visual Studio without x64 libraries | `.\tools\setup-windows.ps1` (Task 1, Step 4) |
| `LINK : fatal error LNK1561: entry point must be defined` | The kernel was built for Windows, by `cargo build --workspace` or `cargo build --package remit-kernel` | Build the kernel with `cargo xtask build` |
| ``failed to run custom build command for `rustversion` `` with `STATUS_ACCESS_VIOLATION` | The random build-script crash from "This PC" | `cargo xtask` retries by itself. For a plain `cargo` command, run it again |
| `xtask: no working QEMU on PATH and Docker is not running` | Docker Desktop is not started | Start Docker Desktop, wait for it, run the command again |
| `xtask: ... does not start; using Docker instead` | A broken QEMU is on `PATH` | Nothing; this is the fallback working |
| `xtask: kernel self-tests timed out after 120 s` | The kernel hangs before it reports a result | Read the last serial line; the hang is right after it |
| `xtask: kernel self-tests failed: the machine reset ...` | A fault with no working handler (triple fault) | Read the last serial line; the fault is right after it |
| `xtask: kernel self-tests failed (the kernel panicked)` | An assertion or a CPU exception | Read the `KERNEL PANIC:` line above it |
| `xtask: another cargo xtask boot is running (process N): wait for it or stop it` | Two `cargo xtask` boots at the same time | Wait for the other one, or end process N |
| `error: toolchain '1.97.1-...' is not installed` | rustup is set not to install toolchains by itself | `rustup toolchain install` |
| A change to `tools/qemu/Dockerfile` has no effect | The image `remit-qemu:1` already exists | Raise the number in `QEMU_IMAGE` in `xtask/src/main.rs` |

## Left for later milestones

- Interrupts from devices and timers, and more than one core (K2).
- Per-core memory pools in place of the one locked allocator (K2).
- Reclaiming the memory Limine marks "bootloader reclaimable" (K2).
- Kernel stacks with a guard page, so that a real stack overflow ends in the double fault that Task 6 handles (K2).
- Caching the cargo build in CI. Measure the job first; the kernel build is small.
