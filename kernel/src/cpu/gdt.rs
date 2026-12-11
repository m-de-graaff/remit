//! The kernel's own segment table.
//!
//! Limine's GDT lives in memory the kernel will later reclaim, so the kernel
//! loads its own before it installs interrupt handlers.

use spin::Once;
use x86_64::instructions::segmentation::{CS, DS, ES, SS, Segment};
use x86_64::structures::gdt::{Descriptor, GlobalDescriptorTable, SegmentSelector};

struct Selectors {
    code: SegmentSelector,
    data: SegmentSelector,
}

static GDT: Once<(GlobalDescriptorTable, Selectors)> = Once::new();

pub fn init() {
    let (gdt, selectors) = GDT.call_once(|| {
        let mut gdt = GlobalDescriptorTable::new();
        let code = gdt.append(Descriptor::kernel_code_segment());
        let data = gdt.append(Descriptor::kernel_data_segment());
        (gdt, Selectors { code, data })
    });

    gdt.load();
    // SAFETY: the selectors index the table that was just loaded.
    unsafe {
        CS::set_reg(selectors.code);
        SS::set_reg(selectors.data);
        DS::set_reg(selectors.data);
        ES::set_reg(selectors.data);
    }
}

/// The selector every interrupt gate must name.
pub fn kernel_code_selector() -> u16 {
    GDT.get().expect("gdt::init has not run").1.code.0
}
