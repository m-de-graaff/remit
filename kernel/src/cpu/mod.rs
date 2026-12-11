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
