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
