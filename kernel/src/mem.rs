//! Memory management: physical frames, page mapping and the kernel heap.
//!
//! Milestone 1 uses one global frame allocator behind a lock. Per-core pools
//! arrive with the per-core scheduler in milestone 2.

use kcore::frames::{FRAME_SIZE, FrameAllocator};
use linked_list_allocator::LockedHeap;
use spin::{Mutex, Once};
use x86_64::registers::control::Cr3;
use x86_64::structures::paging::{
    FrameAllocator as PageTableFrameAllocator, Mapper, OffsetPageTable, Page, PageTable,
    PageTableFlags, PhysFrame, Size4KiB,
};
use x86_64::{PhysAddr, VirtAddr};

use crate::limine;

/// Start of the kernel heap's virtual range. Limine maps physical memory at
/// 0xffff_8000_0000_0000 and the kernel at 0xffff_ffff_8000_0000; this sits
/// between them.
pub const HEAP_START: u64 = 0xffff_c000_0000_0000;
pub const HEAP_SIZE: u64 = 1024 * 1024;

static HHDM_OFFSET: Once<u64> = Once::new();
static FRAMES: Mutex<Option<FrameAllocator<'static>>> = Mutex::new(None);
static MAPPER: Mutex<Option<OffsetPageTable<'static>>> = Mutex::new(None);

#[global_allocator]
static HEAP: LockedHeap = LockedHeap::empty();

pub fn init() {
    let hhdm = limine::HHDM
        .response()
        .expect("bootloader gave no direct-map offset")
        .offset;
    HHDM_OFFSET.call_once(|| hhdm);

    let memmap = limine::MEMMAP
        .response()
        .expect("bootloader gave no memory map");
    let usable = || {
        memmap
            .entries()
            .iter()
            .filter(|entry| entry.kind == limine::MEMMAP_USABLE)
    };

    let max_addr = usable()
        .map(|entry| entry.base + entry.length)
        .max()
        .expect("memory map has no usable region");
    assert!(
        hhdm + max_addr <= HEAP_START,
        "direct map overlaps the kernel heap range"
    );

    // The bitmap itself lives in the first usable region that can hold it.
    let words = FrameAllocator::words_for(max_addr);
    let bitmap_bytes = words as u64 * 8;
    let home = usable()
        .find(|entry| entry.length >= bitmap_bytes + FRAME_SIZE)
        .expect("no usable region can hold the frame bitmap");
    let bitmap_phys = home.base.next_multiple_of(FRAME_SIZE);
    // SAFETY: the range is usable RAM, mapped by the direct map, and nothing
    // else knows about it yet.
    let bitmap =
        unsafe { core::slice::from_raw_parts_mut(phys_to_virt(bitmap_phys) as *mut u64, words) };

    let mut frames = FrameAllocator::new(bitmap, max_addr);
    for entry in usable() {
        frames.release_region(entry.base, entry.length);
    }
    frames.reserve_region(bitmap_phys, bitmap_bytes);
    // Never hand out physical address 0: a null physical pointer should stay invalid.
    frames.reserve_region(0, FRAME_SIZE);
    *FRAMES.lock() = Some(frames);

    let (root, _) = Cr3::read();
    // SAFETY: CR3 holds the active root page table, which the direct map covers.
    let root = unsafe { &mut *(phys_to_virt(root.start_address().as_u64()) as *mut PageTable) };
    // SAFETY: the direct map places all physical memory at `hhdm`.
    *MAPPER.lock() = Some(unsafe { OffsetPageTable::new(root, VirtAddr::new(hhdm)) });

    let flags = PageTableFlags::PRESENT | PageTableFlags::WRITABLE | PageTableFlags::NO_EXECUTE;
    for offset in (0..HEAP_SIZE).step_by(FRAME_SIZE as usize) {
        let frame = alloc_frame().expect("out of memory while mapping the heap");
        map_page(HEAP_START + offset, frame, flags);
    }
    // SAFETY: the range was mapped just above and belongs to the heap alone.
    unsafe { HEAP.lock().init(HEAP_START as *mut u8, HEAP_SIZE as usize) };
}

/// Virtual address at which the direct map exposes physical address `phys`.
pub fn phys_to_virt(phys: u64) -> *mut u8 {
    (HHDM_OFFSET.get().expect("mem::init has not run") + phys) as *mut u8
}

/// Physical address of a free 4 KiB frame, now owned by the caller.
pub fn alloc_frame() -> Option<u64> {
    FRAMES
        .lock()
        .as_mut()
        .expect("mem::init has not run")
        .alloc()
}

/// Gives a frame from [`alloc_frame`] back.
#[allow(dead_code)] // only the self-tests free frames until milestone 2
pub fn free_frame(phys: u64) {
    FRAMES
        .lock()
        .as_mut()
        .expect("mem::init has not run")
        .free(phys)
}

#[allow(dead_code)] // only the self-tests read this until milestone 2
pub fn free_frames() -> usize {
    FRAMES
        .lock()
        .as_ref()
        .expect("mem::init has not run")
        .free_frames()
}

/// Maps the 4 KiB page at virtual address `virt` to the frame at `phys`.
/// Panics if the page is already mapped.
pub fn map_page(virt: u64, phys: u64, flags: PageTableFlags) {
    let page = Page::<Size4KiB>::containing_address(VirtAddr::new(virt));
    let frame = PhysFrame::containing_address(PhysAddr::new(phys));
    let mut mapper = MAPPER.lock();
    let mapper = mapper.as_mut().expect("mem::init has not run");
    // SAFETY: the caller owns `phys`, and the mapping is new, so no existing
    // reference can alias it.
    unsafe {
        mapper
            .map_to(page, frame, flags, &mut PageTableFrames)
            .expect("map_page failed")
            .flush();
    }
}

/// Supplies frames for new page tables.
struct PageTableFrames;

// SAFETY: every frame comes from the kernel frame allocator, so it is unused.
unsafe impl PageTableFrameAllocator<Size4KiB> for PageTableFrames {
    fn allocate_frame(&mut self) -> Option<PhysFrame> {
        alloc_frame().map(|phys| PhysFrame::containing_address(PhysAddr::new(phys)))
    }
}

#[cfg(feature = "selftest")]
pub mod tests {
    use super::*;
    use alloc::boxed::Box;
    use alloc::vec::Vec;

    pub fn frames_are_distinct_and_writable() {
        let before = free_frames();
        let a = alloc_frame().unwrap();
        let b = alloc_frame().unwrap();
        assert_ne!(a, b);
        assert_eq!(a % FRAME_SIZE, 0);
        assert_eq!(b % FRAME_SIZE, 0);
        // SAFETY: both frames were just allocated and the direct map covers them.
        unsafe {
            phys_to_virt(a).cast::<u64>().write(0x1111);
            phys_to_virt(b).cast::<u64>().write(0x2222);
            assert_eq!(phys_to_virt(a).cast::<u64>().read(), 0x1111);
            assert_eq!(phys_to_virt(b).cast::<u64>().read(), 0x2222);
        }
        free_frame(a);
        free_frame(b);
        assert_eq!(free_frames(), before);
    }

    pub fn mapped_page_reaches_its_frame() {
        const SCRATCH: u64 = 0xffff_d000_0000_0000;
        let frame = alloc_frame().unwrap();
        let flags = PageTableFlags::PRESENT | PageTableFlags::WRITABLE | PageTableFlags::NO_EXECUTE;
        map_page(SCRATCH, frame, flags);
        // SAFETY: SCRATCH was mapped to `frame` above; the direct map shows
        // the same frame at a second address.
        unsafe {
            (SCRATCH as *mut u64).write_volatile(0xdead_beef);
            assert_eq!(
                phys_to_virt(frame).cast::<u64>().read_volatile(),
                0xdead_beef
            );
        }
    }

    pub fn heap_allocates_and_reuses() {
        let boxed = Box::new(41u64);
        assert_eq!(*boxed + 1, 42);

        let numbers: Vec<u64> = (0..1000).collect();
        assert_eq!(numbers.iter().sum::<u64>(), 499_500);

        // Far more than HEAP_SIZE in total: only works if freed memory is reused.
        for _ in 0..10_000 {
            let block = Box::new([0u8; 1024]);
            assert_eq!(block[1023], 0);
        }
    }
}
