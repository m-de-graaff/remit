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
    assert_eq!(core::hint::black_box(1) + 1, 2);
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
