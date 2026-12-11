//! The part of the Limine boot protocol that Remit uses (base revision 6).
//!
//! The kernel places request structures in its image. The bootloader finds
//! them by their magic numbers and fills in each `response` pointer before it
//! jumps to `kmain`.
//!
//! Spec: https://github.com/limine-bootloader/limine-protocol/blob/trunk/PROTOCOL.md

use core::cell::UnsafeCell;

const COMMON_MAGIC: [u64; 2] = [0xc7b1dd30df4c8b88, 0x0a82e883a194f07b];
const BASE_REVISION: u64 = 6;

#[repr(C)]
pub struct Request<T: 'static> {
    id: [u64; 4],
    revision: u64,
    response: UnsafeCell<*const T>,
}

// SAFETY: the bootloader writes `response` once, before any kernel code runs.
unsafe impl<T> Sync for Request<T> {}

impl<T> Request<T> {
    const fn new(id: [u64; 2]) -> Self {
        Self {
            id: [COMMON_MAGIC[0], COMMON_MAGIC[1], id[0], id[1]],
            revision: 0,
            response: UnsafeCell::new(core::ptr::null()),
        }
    }

    /// `None` when the bootloader did not answer this request.
    pub fn response(&self) -> Option<&'static T> {
        // SAFETY: the pointer is null or points at a response that lives in
        // bootloader-reclaimable memory, which the kernel never frees.
        unsafe { self.response.get().read_volatile().as_ref() }
    }
}

#[repr(C)]
pub struct HhdmResponse {
    pub revision: u64,
    /// Virtual address at which physical address 0 is mapped.
    pub offset: u64,
}

pub const MEMMAP_USABLE: u64 = 0;

#[repr(C)]
pub struct MemmapEntry {
    pub base: u64,
    pub length: u64,
    pub kind: u64,
}

#[repr(C)]
pub struct MemmapResponse {
    pub revision: u64,
    entry_count: u64,
    entries: *const &'static MemmapEntry,
}

impl MemmapResponse {
    pub fn entries(&self) -> &'static [&'static MemmapEntry] {
        // SAFETY: the bootloader guarantees `entries` points at `entry_count`
        // valid entry pointers.
        unsafe { core::slice::from_raw_parts(self.entries, self.entry_count as usize) }
    }
}

#[repr(C)]
pub struct BootloaderPerformanceResponse {
    pub revision: u64,
    /// All three are microseconds relative to the same arbitrary point.
    pub reset_usec: u64,
    pub init_usec: u64,
    pub exec_usec: u64,
}

#[repr(C)]
pub struct TscFrequencyResponse {
    pub revision: u64,
    /// Ticks per second of the counter read by `rdtsc`.
    pub frequency: u64,
}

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
#[unsafe(link_section = ".requests")]
pub static HHDM: Request<HhdmResponse> = Request::new([0x48dcf1cb8ad2b852, 0x63984e959a98244b]);

#[used]
#[unsafe(link_section = ".requests")]
pub static MEMMAP: Request<MemmapResponse> = Request::new([0x67cf3d9d378a806f, 0xe304acdfc50c3c62]);

#[used]
#[unsafe(link_section = ".requests")]
pub static BOOTLOADER_PERFORMANCE: Request<BootloaderPerformanceResponse> =
    Request::new([0x6b50ad9bf36d13ad, 0xdc4c7e88fc759e17]);

#[used]
#[unsafe(link_section = ".requests")]
pub static TSC_FREQUENCY: Request<TscFrequencyResponse> =
    Request::new([0x10f2ee1d87d195e4, 0xf747a2b78f6ddb31]);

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
