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
