//! Interrupt descriptor table and the CPU exception path.
//!
//! Every exception vector gets a small assembly stub. The stub pushes the
//! vector number (and a zero where the CPU pushes no error code), then jumps
//! to `trap_common`, which saves the registers and calls `trap_dispatch`.

use core::arch::{asm, naked_asm};
use core::sync::atomic::{AtomicU64, Ordering};

use spin::Once;
use x86_64::registers::control::Cr2;

use super::gdt;

/// Everything on the stack when `trap_dispatch` runs, lowest address first.
#[repr(C)]
#[derive(Debug)]
pub struct TrapFrame {
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub rbp: u64,
    pub rbx: u64,
    pub r11: u64,
    pub r10: u64,
    pub r9: u64,
    pub r8: u64,
    pub rdi: u64,
    pub rsi: u64,
    pub rdx: u64,
    pub rcx: u64,
    pub rax: u64,
    pub vector: u64,
    pub error: u64,
    // Pushed by the CPU:
    pub rip: u64,
    pub cs: u64,
    pub rflags: u64,
    pub rsp: u64,
    pub ss: u64,
}

const BREAKPOINT: u64 = 3;
const DOUBLE_FAULT: u64 = 8;
const PAGE_FAULT: u64 = 14;

static BREAKPOINTS: AtomicU64 = AtomicU64::new(0);

/// Number of breakpoint exceptions handled since boot.
#[cfg(feature = "selftest")]
pub fn breakpoint_count() -> u64 {
    BREAKPOINTS.load(Ordering::Relaxed)
}

extern "C" fn trap_dispatch(frame: &mut TrapFrame) {
    // The double-fault self-test causes one on purpose and resumes after it.
    #[cfg(feature = "selftest")]
    if frame.vector == DOUBLE_FAULT && tests::resume_after_expected_double_fault(frame) {
        return;
    }
    match frame.vector {
        BREAKPOINT => {
            BREAKPOINTS.fetch_add(1, Ordering::Relaxed);
        }
        DOUBLE_FAULT => panic!(
            "double fault at rip {:#x} with rsp {:#x}",
            frame.rip, frame.rsp
        ),
        PAGE_FAULT => panic!(
            "page fault accessing {:#x} (error {:#x}) at rip {:#x}",
            Cr2::read_raw(),
            frame.error,
            frame.rip
        ),
        vector => panic!(
            "cpu exception {} (error {:#x}) at rip {:#x}",
            vector, frame.error, frame.rip
        ),
    }
}

/// Saves the registers, calls `trap_dispatch(&mut TrapFrame)`, restores, returns.
///
/// On entry the stack holds the vector, the error code and the CPU's 5-word
/// frame. The CPU aligned the stack to 16 bytes before pushing its frame;
/// 5 + 2 + 15 pushed words keep it aligned at the `call`.
#[unsafe(naked)]
unsafe extern "C" fn trap_common() {
    naked_asm!(
        "push rax",
        "push rcx",
        "push rdx",
        "push rsi",
        "push rdi",
        "push r8",
        "push r9",
        "push r10",
        "push r11",
        "push rbx",
        "push rbp",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "mov rdi, rsp",
        "cld",
        "call {dispatch}",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbp",
        "pop rbx",
        "pop r11",
        "pop r10",
        "pop r9",
        "pop r8",
        "pop rdi",
        "pop rsi",
        "pop rdx",
        "pop rcx",
        "pop rax",
        "add rsp, 16", // drop vector and error code
        "iretq",
        dispatch = sym trap_dispatch,
    )
}

macro_rules! trap_stubs {
    ($( $name:ident = $vector:literal $kind:ident ),* $(,)?) => {
        $( trap_stubs!(@stub $name, $vector, $kind); )*

        /// `(vector, stub address)` for every exception vector.
        const STUBS: &[(u8, unsafe extern "C" fn())] = &[ $( ($vector, $name) ),* ];
    };
    // The CPU pushes no error code for this vector: push a zero in its place.
    (@stub $name:ident, $vector:literal, plain) => {
        #[unsafe(naked)]
        unsafe extern "C" fn $name() {
            naked_asm!(
                "push 0",
                "push {vector}",
                "jmp {common}",
                vector = const $vector,
                common = sym trap_common,
            )
        }
    };
    // The CPU already pushed an error code.
    (@stub $name:ident, $vector:literal, error) => {
        #[unsafe(naked)]
        unsafe extern "C" fn $name() {
            naked_asm!(
                "push {vector}",
                "jmp {common}",
                vector = const $vector,
                common = sym trap_common,
            )
        }
    };
}

trap_stubs! {
    trap_0 = 0 plain,   // divide error
    trap_1 = 1 plain,   // debug
    trap_2 = 2 plain,   // non-maskable interrupt
    trap_3 = 3 plain,   // breakpoint
    trap_4 = 4 plain,   // overflow
    trap_5 = 5 plain,   // bound range exceeded
    trap_6 = 6 plain,   // invalid opcode
    trap_7 = 7 plain,   // device not available
    trap_8 = 8 error,   // double fault
    trap_9 = 9 plain,   // reserved
    trap_10 = 10 error, // invalid TSS
    trap_11 = 11 error, // segment not present
    trap_12 = 12 error, // stack-segment fault
    trap_13 = 13 error, // general protection fault
    trap_14 = 14 error, // page fault
    trap_15 = 15 plain, // reserved
    trap_16 = 16 plain, // x87 floating-point
    trap_17 = 17 error, // alignment check
    trap_18 = 18 plain, // machine check
    trap_19 = 19 plain, // SIMD floating-point
    trap_20 = 20 plain, // virtualization
    trap_21 = 21 error, // control protection
    trap_22 = 22 plain, // reserved
    trap_23 = 23 plain, // reserved
    trap_24 = 24 plain, // reserved
    trap_25 = 25 plain, // reserved
    trap_26 = 26 plain, // reserved
    trap_27 = 27 plain, // reserved
    trap_28 = 28 plain, // hypervisor injection
    trap_29 = 29 error, // VMM communication
    trap_30 = 30 error, // security
    trap_31 = 31 plain, // reserved
}

/// One 16-byte IDT entry.
#[repr(C)]
#[derive(Clone, Copy)]
struct Gate {
    offset_low: u16,
    selector: u16,
    ist: u8,
    flags: u8,
    offset_mid: u16,
    offset_high: u32,
    reserved: u32,
}

impl Gate {
    const MISSING: Gate = Gate {
        offset_low: 0,
        selector: 0,
        ist: 0,
        flags: 0,
        offset_mid: 0,
        offset_high: 0,
        reserved: 0,
    };

    fn new(handler: u64, selector: u16, ist: u8) -> Gate {
        Gate {
            offset_low: handler as u16,
            selector,
            ist,
            flags: 0x8e, // present, ring 0, interrupt gate (interrupts off on entry)
            offset_mid: (handler >> 16) as u16,
            offset_high: (handler >> 32) as u32,
            reserved: 0,
        }
    }
}

#[repr(C, packed)]
struct TablePointer {
    limit: u16,
    base: u64,
}

static IDT: Once<[Gate; 256]> = Once::new();

pub fn init() {
    let idt = IDT.call_once(|| {
        let selector = gdt::kernel_code_selector();
        let mut idt = [Gate::MISSING; 256];
        for &(vector, stub) in STUBS {
            let ist = if vector as u64 == DOUBLE_FAULT {
                gdt::DOUBLE_FAULT_IST
            } else {
                0
            };
            idt[vector as usize] = Gate::new(stub as usize as u64, selector, ist);
        }
        idt
    });

    let pointer = TablePointer {
        limit: (size_of::<[Gate; 256]>() - 1) as u16,
        base: idt.as_ptr() as u64,
    };
    // SAFETY: `pointer` describes a valid IDT that lives for the rest of the run.
    unsafe {
        asm!("lidt [{}]", in(reg) &pointer, options(readonly, nostack, preserves_flags));
    }
}

#[cfg(feature = "selftest")]
pub mod tests {
    use core::sync::atomic::AtomicBool;

    use super::*;

    pub fn breakpoint_returns() {
        let before = breakpoint_count();
        x86_64::instructions::interrupts::int3();
        assert_eq!(breakpoint_count(), before + 1);
    }

    pub fn trap_frame_matches_the_stub_pushes() {
        // 15 saved registers + vector + error + the CPU's 5 words.
        assert_eq!(size_of::<TrapFrame>(), 22 * 8);
        assert_eq!(size_of::<Gate>(), 16);
    }

    static EXPECTING_DOUBLE_FAULT: AtomicBool = AtomicBool::new(false);
    static RESUME_RIP: AtomicU64 = AtomicU64::new(0);
    static RESUME_RSP: AtomicU64 = AtomicU64::new(0);
    static DOUBLE_FAULT_FRAME: AtomicU64 = AtomicU64::new(0);

    /// Called by `trap_dispatch` on a double fault. When the test below
    /// caused it, records where the handler's stack is and sends the CPU
    /// back to the test. Returns false for any other double fault.
    pub(super) fn resume_after_expected_double_fault(frame: &mut TrapFrame) -> bool {
        if !EXPECTING_DOUBLE_FAULT.swap(false, Ordering::Relaxed) {
            return false;
        }
        DOUBLE_FAULT_FRAME.store(frame as *const TrapFrame as u64, Ordering::Relaxed);
        frame.rip = RESUME_RIP.load(Ordering::Relaxed);
        frame.rsp = RESUME_RSP.load(Ordering::Relaxed);
        true
    }

    /// Points the stack at unmapped memory and pushes. The push page-faults,
    /// the CPU cannot push the page fault's frame either, and that makes a
    /// double fault. Only a handler with its own stack can run from there.
    pub fn double_fault_runs_on_its_own_stack() {
        // A valid address that neither Limine nor the kernel maps.
        const UNMAPPED: u64 = 0xffff_e000_0000_1000;

        EXPECTING_DOUBLE_FAULT.store(true, Ordering::Relaxed);
        // SAFETY: the double-fault handler puts `rsp` back and resumes at
        // label 2 with every other register as it was at the `push`.
        unsafe {
            asm!(
                "lea {scratch}, [rip + 2f]",
                "mov [rip + {resume_rip}], {scratch}",
                "mov [rip + {resume_rsp}], rsp",
                "mov rsp, {unmapped}",
                "push rax",
                "2:",
                scratch = out(reg) _,
                unmapped = in(reg) UNMAPPED,
                resume_rip = sym RESUME_RIP,
                resume_rsp = sym RESUME_RSP,
            );
        }
        assert!(
            !EXPECTING_DOUBLE_FAULT.load(Ordering::Relaxed),
            "the push did not cause a double fault"
        );

        let frame = DOUBLE_FAULT_FRAME.load(Ordering::Relaxed);
        let stack = gdt::double_fault_stack();
        assert!(
            stack.contains(&frame),
            "double-fault handler ran at {frame:#x}, outside its stack {stack:#x?}"
        );
    }
}
