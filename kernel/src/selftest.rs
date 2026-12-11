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
