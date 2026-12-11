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
