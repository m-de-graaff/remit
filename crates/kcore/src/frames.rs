//! Physical frame allocator: one bit per 4 KiB frame, set means in use.
//!
//! The allocator owns no memory. The caller hands it a bitmap, which lets the
//! same code run in the kernel (bitmap in physical RAM) and in host tests
//! (bitmap on the stack).

pub const FRAME_SIZE: u64 = 4096;

pub struct FrameAllocator<'a> {
    bitmap: &'a mut [u64],
    frames: usize,
    free: usize,
    hint: usize,
}

impl<'a> FrameAllocator<'a> {
    /// Number of `u64` words needed to track every frame below `max_addr`.
    pub fn words_for(max_addr: u64) -> usize {
        (max_addr.div_ceil(FRAME_SIZE) as usize).div_ceil(64)
    }

    /// Covers physical addresses `0..max_addr`. Every frame starts in use;
    /// call [`Self::release_region`] for each usable region.
    pub fn new(bitmap: &'a mut [u64], max_addr: u64) -> Self {
        let frames = max_addr.div_ceil(FRAME_SIZE) as usize;
        assert!(bitmap.len() * 64 >= frames, "frame bitmap is too small");
        bitmap.fill(u64::MAX);
        Self {
            bitmap,
            frames,
            free: 0,
            hint: 0,
        }
    }

    /// Marks every whole frame inside `base..base + len` as free.
    /// A frame only partly inside the region stays in use.
    pub fn release_region(&mut self, base: u64, len: u64) {
        let first = base.div_ceil(FRAME_SIZE) as usize;
        let end = (((base + len) / FRAME_SIZE) as usize).min(self.frames);
        for frame in first..end {
            if self.is_used(frame) {
                self.clear(frame);
                self.free += 1;
            }
        }
    }

    /// Marks every frame that touches `base..base + len` as in use.
    pub fn reserve_region(&mut self, base: u64, len: u64) {
        let first = (base / FRAME_SIZE) as usize;
        let end = ((base + len).div_ceil(FRAME_SIZE) as usize).min(self.frames);
        for frame in first..end {
            if !self.is_used(frame) {
                self.set(frame);
                self.free -= 1;
            }
        }
    }

    /// Returns the physical address of a free frame and marks it in use.
    pub fn alloc(&mut self) -> Option<u64> {
        let words = self.bitmap.len();
        let start = self.hint / 64;
        for i in 0..words {
            let word = (start + i) % words;
            if self.bitmap[word] != u64::MAX {
                // Bits past `self.frames` are always set, so this is a real frame.
                let bit = (!self.bitmap[word]).trailing_zeros() as usize;
                let frame = word * 64 + bit;
                self.set(frame);
                self.free -= 1;
                self.hint = frame + 1;
                return Some(frame as u64 * FRAME_SIZE);
            }
        }
        None
    }

    /// Returns a frame handed out by [`Self::alloc`].
    pub fn free(&mut self, addr: u64) {
        assert!(
            addr.is_multiple_of(FRAME_SIZE),
            "free: {addr:#x} is not frame-aligned"
        );
        let frame = (addr / FRAME_SIZE) as usize;
        assert!(
            frame < self.frames && self.is_used(frame),
            "free: frame {addr:#x} is not allocated"
        );
        self.clear(frame);
        self.free += 1;
        self.hint = self.hint.min(frame);
    }

    pub fn free_frames(&self) -> usize {
        self.free
    }

    fn is_used(&self, frame: usize) -> bool {
        self.bitmap[frame / 64] & (1 << (frame % 64)) != 0
    }

    fn set(&mut self, frame: usize) {
        self.bitmap[frame / 64] |= 1 << (frame % 64);
    }

    fn clear(&mut self, frame: usize) {
        self.bitmap[frame / 64] &= !(1 << (frame % 64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    #[test]
    fn words_for_rounds_up() {
        assert_eq!(FrameAllocator::words_for(0), 0);
        assert_eq!(FrameAllocator::words_for(1), 1);
        assert_eq!(FrameAllocator::words_for(64 * FRAME_SIZE), 1);
        assert_eq!(FrameAllocator::words_for(64 * FRAME_SIZE + 1), 2);
    }

    #[test]
    fn new_allocator_has_nothing_to_give() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        assert_eq!(frames.free_frames(), 0);
        assert_eq!(frames.alloc(), None);
    }

    #[test]
    fn release_region_only_frees_whole_frames() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        // 0x1800..0x4800 fully contains frames 0x2000 and 0x3000 only.
        frames.release_region(0x1800, 0x3000);
        assert_eq!(frames.free_frames(), 2);
        let mut got = [frames.alloc().unwrap(), frames.alloc().unwrap()];
        got.sort();
        assert_eq!(got, [0x2000, 0x3000]);
        assert_eq!(frames.alloc(), None);
    }

    #[test]
    fn freed_frame_is_handed_out_again() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        frames.release_region(0x10000, 2 * FRAME_SIZE);
        let a = frames.alloc().unwrap();
        let _b = frames.alloc().unwrap();
        assert_eq!(frames.alloc(), None);
        frames.free(a);
        assert_eq!(frames.free_frames(), 1);
        assert_eq!(frames.alloc(), Some(a));
    }

    #[test]
    fn reserve_region_covers_partial_frames() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        frames.release_region(0, 8 * FRAME_SIZE);
        // 0x1800..0x2800 touches frames 0x1000 and 0x2000.
        frames.reserve_region(0x1800, 0x1000);
        assert_eq!(frames.free_frames(), 6);
        for _ in 0..6 {
            let addr = frames.alloc().unwrap();
            assert!(addr != 0x1000 && addr != 0x2000);
        }
    }

    #[test]
    fn never_hands_out_frames_past_max_addr() {
        // 10 frames tracked in a 64-bit word: bits 10..64 must stay in use.
        let mut bitmap = [0u64; 1];
        let mut frames = FrameAllocator::new(&mut bitmap, 10 * FRAME_SIZE);
        frames.release_region(0, 100 * FRAME_SIZE);
        assert_eq!(frames.free_frames(), 10);
        for _ in 0..10 {
            assert!(frames.alloc().unwrap() < 10 * FRAME_SIZE);
        }
        assert_eq!(frames.alloc(), None);
    }

    #[test]
    #[should_panic(expected = "is not allocated")]
    fn freeing_a_free_frame_panics() {
        let mut bitmap = [0u64; 4];
        let mut frames = FrameAllocator::new(&mut bitmap, MIB);
        frames.release_region(0, MIB);
        frames.free(0x5000);
    }
}
