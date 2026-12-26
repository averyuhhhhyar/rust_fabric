//! Ordered mixed-width stores on byte-aligned output. A fault preserves all
//! earlier stores, including overlapping bytes, and skips all later stores.
use fabric::__private::contain_unwind;
use std::slice;

fn store(dst: &mut [u8], offset: usize, bytes: &[u8]) -> bool {
    let Some(target) = dst.get_mut(offset..offset + bytes.len()) else {
        return false;
    };
    target.copy_from_slice(bytes);
    true
}

fn write_record(dst: &mut [u8], prefix: i32, payload: i64, suffix: i32) -> i32 {
    if !store(dst, 0, &prefix.to_ne_bytes()) {
        return 0;
    }
    if !store(dst, 5, &payload.to_ne_bytes()) {
        return 1;
    }
    if !store(dst, 11, &suffix.to_ne_bytes()) {
        return 2;
    }
    // This backpatch succeeds only if every earlier write did.
    if !store(dst, 2, &suffix.to_ne_bytes()) {
        return 3;
    }
    4
}

/// # Safety
/// The ordinary downcall borrows an exclusive, writable native byte slice for
/// this invocation. The Java caller must supply its exact length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bench_ordered(
    ptr: *mut u8,
    length: i32,
    prefix: i32,
    payload: i64,
    suffix: i32,
) -> i32 {
    if ptr.is_null() || !(0..=32).contains(&length) {
        return -1;
    }
    contain_unwind(|| {
        // SAFETY: the caller lends the confined segment until this call returns.
        let dst = unsafe { slice::from_raw_parts_mut(ptr, length as usize) };
        write_record(dst, prefix, payload, suffix)
    })
    .unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_long_store_does_not_partially_write_or_backpatch() {
        for len in 4..13 {
            let mut bytes = [0x5a; 16];
            assert_eq!(write_record(&mut bytes[..len], -1, -1, 0), 1);
            assert_eq!(bytes[..4], [0xff; 4]);
            assert_eq!(bytes[4..], [0x5a; 12]);
        }
    }
}
