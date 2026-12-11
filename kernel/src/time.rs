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
