//! CPU control.

/// Stops this core for good. Interrupts are off, so `hlt` never returns.
pub fn halt() -> ! {
    loop {
        x86_64::instructions::hlt();
    }
}
