//! The part of the Limine boot protocol that Remit uses (base revision 6).
//!
//! The kernel places request structures in its image. The bootloader finds
//! them by their magic numbers and fills in each `response` pointer before it
//! jumps to `kmain`.
//!
//! Spec: https://github.com/limine-bootloader/limine-protocol/blob/trunk/PROTOCOL.md

use core::cell::UnsafeCell;

const BASE_REVISION: u64 = 6;

struct BaseRevisionTag(UnsafeCell<[u64; 3]>);

// SAFETY: written once by the bootloader before any kernel code runs.
unsafe impl Sync for BaseRevisionTag {}

#[used]
#[unsafe(link_section = ".requests_start_marker")]
static START_MARKER: [u64; 4] = [
    0xf6b8f4b39de7d1ae,
    0xfab91a6940fcb9cf,
    0x785c6ed015d3e316,
    0x181e920a7852b9d9,
];

#[used]
#[unsafe(link_section = ".requests")]
static BASE_REVISION_TAG: BaseRevisionTag = BaseRevisionTag(UnsafeCell::new([
    0xf9562b2d5c95a6c8,
    0x6a7b384944536bdc,
    BASE_REVISION,
]));

#[used]
#[unsafe(link_section = ".requests_end_marker")]
static END_MARKER: [u64; 2] = [0xadc0e0531bb10d03, 0x9572709f31764c62];

/// The bootloader sets the third word of the tag to 0 when it supports the
/// requested base revision.
pub fn base_revision_supported() -> bool {
    // SAFETY: the tag is a valid, aligned `[u64; 3]`.
    unsafe {
        (BASE_REVISION_TAG.0.get() as *const u64)
            .add(2)
            .read_volatile()
            == 0
    }
}
