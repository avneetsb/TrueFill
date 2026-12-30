//! RAII `16 KiB` page-aligned buffer (`tf-p3-f1-t1`, `ADR-C15-03`) for zero-copy Apple
//! Silicon Unified Memory (`newBufferWithBytesNoCopy`) with identical alignment invariants on
//! Linux CI. Zero raw pointers escape this module.

use core::ptr::NonNull;
use std::sync::Arc;

use crate::AppleSysError;

/// Apple Silicon unified-memory VM page size (`16 KiB`).
pub const APPLE_SILICON_PAGE_SIZE: usize = 16_384;
/// Legacy alias kept for Phase 0 spike compatibility.
pub const APPLE_PAGE_BYTES: usize = APPLE_SILICON_PAGE_SIZE;

/// Safe `16 KiB`-aligned RAII heap buffer supporting zero-copy Metal `StorageModeShared` mapping
/// and `Arc`-pinned GPU command completion lifetimes.
pub struct PageAlignedBuffer {
    ptr: NonNull<u8>,
    len: usize,
    cap: usize,
}

// SAFETY: `PageAlignedBuffer` exclusively owns its `posix_memalign` allocation; `&self` only
// exposes immutable views and `&mut self` is required for mutation.
unsafe impl Send for PageAlignedBuffer {}
// SAFETY: Shared references cannot mutate buffer contents without exclusive `&mut self`.
unsafe impl Sync for PageAlignedBuffer {}

impl PageAlignedBuffer {
    /// Allocate at least `len_bytes` rounded up to an exact multiple of `APPLE_SILICON_PAGE_SIZE`
    /// (`16_384` B), zero-initialized, rejecting `0` or overflowing sizes.
    pub fn alloc(len_bytes: usize) -> Result<Self, AppleSysError> {
        if len_bytes == 0 {
            return Err(AppleSysError::ZeroLength);
        }
        let cap = len_bytes
            .checked_next_multiple_of(APPLE_SILICON_PAGE_SIZE)
            .ok_or(AppleSysError::SizeOverflow)?;

        let mut raw: *mut core::ffi::c_void = core::ptr::null_mut();
        // SAFETY: `APPLE_SILICON_PAGE_SIZE` (`16_384`) is a power of two >= `size_of::<*mut c_void>()`
        // and `cap > 0` is a multiple of `APPLE_SILICON_PAGE_SIZE`.
        let rc = unsafe { libc::posix_memalign(&mut raw, APPLE_SILICON_PAGE_SIZE, cap) };
        if rc != 0 || raw.is_null() {
            return Err(AppleSysError::AllocFailed(rc));
        }

        let addr = raw as usize;
        if !addr.is_multiple_of(APPLE_SILICON_PAGE_SIZE)
            || !cap.is_multiple_of(APPLE_SILICON_PAGE_SIZE)
        {
            // SAFETY: `raw` was just returned by `posix_memalign` and must be freed on invariant failure.
            unsafe {
                libc::free(raw);
            }
            return Err(AppleSysError::AllocFailed(libc::EINVAL));
        }

        // SAFETY: `raw` is a valid uniquely owned writable buffer of `cap` bytes.
        unsafe {
            core::ptr::write_bytes(raw.cast::<u8>(), 0, cap);
        }
        let ptr = NonNull::new(raw.cast::<u8>()).ok_or(AppleSysError::AllocFailed(rc))?;
        Ok(Self {
            ptr,
            len: len_bytes,
            cap,
        })
    }

    /// Logical requested byte length (`<= capacity_bytes()`).
    #[must_use]
    pub const fn len_bytes(&self) -> usize {
        self.len
    }

    /// Allocated byte capacity (always an exact multiple of `APPLE_SILICON_PAGE_SIZE`).
    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.cap
    }

    /// Allocated byte capacity (`APPLE_SILICON_PAGE_SIZE` multiple).
    #[must_use]
    pub const fn capacity_bytes(&self) -> usize {
        self.cap
    }

    /// Returns `true` iff both base address and capacity are aligned to `16_384` bytes.
    #[must_use]
    pub fn is_page_aligned(&self) -> bool {
        (self.ptr.as_ptr() as usize).is_multiple_of(APPLE_SILICON_PAGE_SIZE)
            && self.cap.is_multiple_of(APPLE_SILICON_PAGE_SIZE)
    }

    /// Immutable byte slice covering the full allocated page-aligned capacity.
    #[must_use]
    pub fn as_slice(&self) -> &[u8] {
        // SAFETY: `self` exclusively owns `cap` initialized bytes for its lifetime.
        unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.cap) }
    }

    /// Mutable byte slice covering the full allocated page-aligned capacity.
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: `&mut self` guarantees exclusive access to `cap` initialized bytes.
        unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.cap) }
    }

    /// Legacy alias for [`Self::as_slice`].
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.as_slice()
    }

    /// Wrap this buffer in an `Arc` for safe lifetime pinning across Metal command completion handlers.
    #[must_use]
    pub fn into_shared_arc(self) -> Arc<Self> {
        Arc::new(self)
    }

    /// Copy `src` elements into the start of the aligned buffer.
    pub fn write_slice<T: Copy>(&mut self, src: &[T]) -> Result<(), AppleSysError> {
        let byte_len = core::mem::size_of_val(src);
        if byte_len > self.cap {
            return Err(AppleSysError::SizeOverflow);
        }
        // SAFETY: `src` and `self.ptr` do not overlap and `byte_len <= self.cap`.
        unsafe {
            core::ptr::copy_nonoverlapping(src.as_ptr().cast::<u8>(), self.ptr.as_ptr(), byte_len);
        }
        Ok(())
    }

    /// Read `count` typed elements from the start of the aligned buffer.
    #[must_use]
    pub fn read_slice<T: Copy>(&self, count: usize) -> &[T] {
        let needed = count.saturating_mul(core::mem::size_of::<T>());
        debug_assert!(needed <= self.cap);
        // SAFETY: `self.ptr` is `16_384`-byte aligned and initialized across `self.cap` bytes.
        unsafe { core::slice::from_raw_parts(self.ptr.as_ptr().cast::<T>(), count) }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn non_null_void(&self) -> NonNull<core::ffi::c_void> {
        self.ptr.cast::<core::ffi::c_void>()
    }
}

impl Drop for PageAlignedBuffer {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` was allocated exclusively via `libc::posix_memalign` in `Self::alloc`.
        unsafe {
            libc::free(self.ptr.as_ptr().cast::<core::ffi::c_void>());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_alloc_enforces_16kib_alignment_zero_init_rejects_zero_and_overflow() {
        assert_eq!(
            PageAlignedBuffer::alloc(0).err(),
            Some(AppleSysError::ZeroLength)
        );
        assert_eq!(
            PageAlignedBuffer::alloc(usize::MAX).err(),
            Some(AppleSysError::SizeOverflow)
        );

        let mut buf = PageAlignedBuffer::alloc(100).expect("alloc 100 B");
        assert_eq!(buf.len_bytes(), 100);
        assert_eq!(buf.capacity_bytes(), APPLE_SILICON_PAGE_SIZE);
        assert!(buf.is_page_aligned());
        assert!(buf.as_slice().iter().all(|&b| b == 0));

        buf.as_mut_slice()[0..4].copy_from_slice(&[1, 2, 3, 4]);
        let shared = buf.into_shared_arc();
        assert!(shared.is_page_aligned());
        assert_eq!(&shared.as_slice()[0..4], &[1, 2, 3, 4]);

        let multi = PageAlignedBuffer::alloc(APPLE_SILICON_PAGE_SIZE + 1).expect("alloc 2 pages");
        assert_eq!(multi.capacity_bytes(), 2 * APPLE_SILICON_PAGE_SIZE);
        assert!(multi.is_page_aligned());
    }
}
