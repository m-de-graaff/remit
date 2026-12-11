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
