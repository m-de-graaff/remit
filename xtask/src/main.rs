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
