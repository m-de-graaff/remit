//! The kernel's own segment table and task state segment.
//!
//! Limine's GDT lives in memory the kernel will later reclaim, and it has no
//! TSS. The TSS is what gives the double-fault handler a known-good stack.

use spin::Once;
use x86_64::VirtAddr;
use x86_64::instructions::segmentation::{CS, DS, ES, SS, Segment};
use x86_64::instructions::tables::load_tss;
use x86_64::structures::gdt::{Descriptor, GlobalDescriptorTable, SegmentSelector};
use x86_64::structures::tss::TaskStateSegment;

/// Interrupt-stack-table slot used by the double-fault gate (1-based, as the
/// IDT encodes it).
pub const DOUBLE_FAULT_IST: u8 = 1;

const DOUBLE_FAULT_STACK_SIZE: usize = 5 * 4096;
static mut DOUBLE_FAULT_STACK: [u8; DOUBLE_FAULT_STACK_SIZE] = [0; DOUBLE_FAULT_STACK_SIZE];

struct Selectors {
    code: SegmentSelector,
    data: SegmentSelector,
    tss: SegmentSelector,
}

static TSS: Once<TaskStateSegment> = Once::new();
static GDT: Once<(GlobalDescriptorTable, Selectors)> = Once::new();

pub fn init() {
    let tss = TSS.call_once(|| {
        let mut tss = TaskStateSegment::new();
        let stack_bottom = VirtAddr::from_ptr(&raw const DOUBLE_FAULT_STACK);
        // Stacks grow down, so the entry is the top of the array.
        tss.interrupt_stack_table[(DOUBLE_FAULT_IST - 1) as usize] =
            stack_bottom + DOUBLE_FAULT_STACK_SIZE as u64;
        tss
    });

    let (gdt, selectors) = GDT.call_once(|| {
        let mut gdt = GlobalDescriptorTable::new();
        let code = gdt.append(Descriptor::kernel_code_segment());
        let data = gdt.append(Descriptor::kernel_data_segment());
        let tss = gdt.append(Descriptor::tss_segment(tss));
        (gdt, Selectors { code, data, tss })
    });

    gdt.load();
    // SAFETY: the selectors index the table that was just loaded.
    unsafe {
        CS::set_reg(selectors.code);
        SS::set_reg(selectors.data);
        DS::set_reg(selectors.data);
        ES::set_reg(selectors.data);
        load_tss(selectors.tss);
    }
}

/// The addresses the double-fault stack covers.
#[cfg(feature = "selftest")]
pub fn double_fault_stack() -> core::ops::Range<u64> {
    let bottom = (&raw const DOUBLE_FAULT_STACK) as u64;
    bottom..bottom + DOUBLE_FAULT_STACK_SIZE as u64
}

/// The selector every interrupt gate must name.
pub fn kernel_code_selector() -> u16 {
    GDT.get().expect("gdt::init has not run").1.code.0
}
