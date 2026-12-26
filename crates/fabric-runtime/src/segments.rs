//! Dynamic borrow checks at the Panama boundary. The Java stub checks that
//! direct slices are backed by confined native segments. Within the owning
//! thread, reject overlapping writers including indirect nested downcalls.
use std::cell::RefCell;

#[doc(hidden)]
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    start: usize,
    end: usize,
    writable: bool,
}

impl Segment {
    /// Validate numeric bounds without dereferencing the caller's pointer.
    #[doc(hidden)]
    pub fn checked<T>(data: *const T, len: i32, writable: bool) -> Option<Self> {
        let bytes = usize::try_from(len).ok()?.checked_mul(size_of::<T>())?;
        if bytes > isize::MAX as usize || bytes > 0 && (data.is_null() || !data.is_aligned()) {
            return None;
        }
        let start = data.addr();
        Some(Self {
            start,
            end: start.checked_add(bytes)?,
            writable,
        })
    }

    fn conflicts(self, other: Self) -> bool {
        (self.writable || other.writable) && self.start.max(other.start) < self.end.min(other.end)
    }
}

thread_local! {
    // Keep capacity between calls. A registration is held only while the
    // foreign data may be borrowed. Do not retain the RefCell borrow while
    // calling mod code, which may synchronously trigger another export.
    static ACTIVE: RefCell<Vec<Segment>> = const { RefCell::new(Vec::new()) };
}

struct Release(usize);

impl Drop for Release {
    fn drop(&mut self) {
        ACTIVE.with_borrow_mut(|stack| stack.truncate(self.0));
    }
}

/// Return -3 before handing Rust two aliases to the same writable bytes.
#[doc(hidden)]
pub fn with_segments(regions: &[Segment], call: impl FnOnce() -> i32) -> i32 {
    let active = ACTIVE.with_borrow_mut(|stack| {
        for (i, &region) in regions.iter().enumerate() {
            if stack
                .iter()
                .chain(&regions[..i])
                .any(|&other| region.conflicts(other))
            {
                return None;
            }
        }
        let start = stack.len();
        stack.extend_from_slice(regions);
        Some(Release(start))
    });
    let Some(_guard) = active else { return -3 };
    call()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_ranges_reject_misalignment_invalid_lengths_and_address_wrap() {
        let aligned = std::ptr::without_provenance::<u32>(8);
        assert!(Segment::checked(aligned, -1, false).is_none());
        assert!(Segment::checked(std::ptr::null::<u32>(), 1, true).is_none());
        assert!(Segment::checked(std::ptr::null::<u32>(), 0, true).is_some());
        assert!(Segment::checked(std::ptr::without_provenance::<u32>(9), 2, true).is_none());
        assert!(
            Segment::checked(std::ptr::without_provenance::<u8>(usize::MAX), 2, true).is_none()
        );
    }

    #[test]
    fn nested_reentry_protects_writers_and_unwinds_the_borrow_stack() {
        let data = [0i32; 8];
        let range = |start: usize, count, write| {
            Segment::checked(data[start..].as_ptr(), count, write).unwrap()
        };
        let read = range(0, 4, false);
        let write = range(3, 5, true);
        let adjacent = range(4, 4, true);
        let empty = range(3, 0, true);
        assert_eq!(with_segments(&[read, write], || unreachable!()), -3);
        assert_eq!(with_segments(&[read, read, adjacent, empty], || 4), 4);
        let result = std::panic::catch_unwind(|| {
            with_segments(&[write], || {
                assert_eq!(with_segments(&[read], || unreachable!()), -3);
                assert_eq!(with_segments(&[range(0, 3, true)], || 1), 1);
                panic!("test unwind");
            });
        });
        assert!(result.is_err());
        assert_eq!(with_segments(&[write], || 2), 2);
    }
}
