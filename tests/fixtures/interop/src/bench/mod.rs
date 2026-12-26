//! Transport comparisons for the development JVM only. Every buffer is private
//! to the single benchmark thread. No callback can observe a borrowed buffer.
mod access;
mod commands;
mod kernels;
mod ordered;
mod schedule;

use fabric::__private::contain_unwind;
use jni::{
    EnvUnowned,
    elements::ReleaseMode,
    errors::{Error, ThrowRuntimeExAndDefault},
    jni_mangle,
    objects::{JByteArray, JByteBuffer, JClass},
};
use std::{
    alloc::{Layout, alloc_zeroed, dealloc},
    cell::RefCell,
    ptr, slice,
};

const READ: i32 = 0;
const WRITE: i32 = 1;
const ROUND: i32 = 2;
const LIMIT: usize = 64 << 20;

fn operation(data: &mut [i8], mode: i32, seed: i32) -> i64 {
    match mode {
        READ => return data.iter().map(|b| i64::from(b.cast_unsigned())).sum(),
        WRITE => data.fill(seed as i8),
        ROUND => data.iter_mut().for_each(|b| *b ^= seed as i8),
        _ => return -1,
    }
    0
}

#[jni_mangle("rustfabric.bench.Transfer")]
pub fn scalar(_: EnvUnowned<'_>, _: JClass<'_>, value: i32) -> i32 {
    super::interop_step(value)
}

#[jni_mangle("rustfabric.bench.Transfer")]
pub fn array<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass<'a>,
    input: JByteArray<'a>,
    mode: i32,
    seed: i32,
) -> i64 {
    env.with_env(|env| {
        let release = if mode == READ {
            ReleaseMode::NoCopyBack
        } else {
            ReleaseMode::CopyBack
        };
        // SAFETY: the fixture owns this array exclusively and never calls back
        // into Java while the one element guard exists. No critical regions.
        let mut bytes = unsafe { input.get_elements(env, release)? };
        Ok::<_, Error>(operation(&mut bytes, mode, seed))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

thread_local! {
    static REGION: RefCell<Vec<i8>> = const { RefCell::new(Vec::new()) };
}

#[jni_mangle("rustfabric.bench.Transfer")]
pub fn release(mut env: EnvUnowned<'_>, _: JClass<'_>) {
    env.with_env(|_| {
        REGION.set(Vec::new());
        Ok::<_, Error>(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[jni_mangle("rustfabric.bench.Transfer")]
pub fn region<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass<'a>,
    input: JByteArray<'a>,
    mode: i32,
    seed: i32,
) -> i64 {
    env.with_env(|env| {
        let len = input.len(env)?;
        if len > LIMIT {
            return Err(Error::IndexOutOfBounds);
        }
        REGION.with_borrow_mut(|bytes| {
            bytes.resize(len, 0);
            if mode != WRITE {
                input.get_region(env, 0, bytes)?;
            }
            let result = operation(bytes, mode, seed);
            if mode != READ {
                input.set_region(env, 0, bytes)?;
            }
            Ok::<_, Error>(result)
        })
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[jni_mangle("rustfabric.bench.Transfer")]
pub fn direct<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass<'a>,
    input: JByteBuffer<'a>,
    mode: i32,
    seed: i32,
) -> i64 {
    env.with_env(|env| {
        let len = env.get_direct_buffer_capacity(&input)?;
        if len > LIMIT {
            return Err(Error::IndexOutOfBounds);
        }
        if len == 0 {
            return Ok(operation(&mut [], mode, seed));
        }
        let data = env.get_direct_buffer_address(&input)?;
        // SAFETY: Transfer passes one exclusively borrowed, writable direct
        // buffer. The JNI parameter keeps it alive until the slice expires.
        let bytes = unsafe { slice::from_raw_parts_mut(data.cast(), len) };
        Ok(operation(bytes, mode, seed))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// # Safety
/// The Java caller must exclusively lend an initialized, writable range of
/// exactly len bytes. The arena remains live until the downcall returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bench_transfer(data: *mut i8, len: i32, mode: i32, seed: i32) -> i64 {
    if data.is_null() || len < 0 || len as usize > LIMIT {
        return -1;
    }
    contain_unwind(|| {
        // SAFETY: the private downcall supplies the range described above.
        let bytes = unsafe { slice::from_raw_parts_mut(data, len as usize) };
        operation(bytes, mode, seed)
    })
    .unwrap_or(-1)
}

/// # Safety
/// The caller provides eight readable bytes for this single unaligned load.
/// This and interop_step are the only leaf operations benchmarked as critical.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bench_peek(data: *const i64) -> i64 {
    // SAFETY: the short, private downcall guarantees eight readable bytes.
    unsafe { data.read_unaligned() }
}

// SAFETY: the harness declares this symbol as (int, int) -> long.
// This benchmark-only batched operation is deliberately never critical.
#[unsafe(no_mangle)]
pub extern "C" fn bench_steps(mut seed: i32, count: i32) -> i64 {
    let mut sum = 0_i64;
    for _ in 0..count {
        seed = super::interop_step(seed);
        sum = sum.wrapping_add(i64::from(seed));
    }
    sum
}

fn layout(len: i32) -> Option<Layout> {
    let n = usize::try_from(len).ok()?;
    if n > LIMIT {
        return None;
    }
    Layout::from_size_align(n.max(1), 64).ok()
}

// SAFETY: the benchmark loads this symbol as (int) -> address.
#[unsafe(no_mangle)]
pub extern "C" fn bench_allocate(len: i32) -> *mut u8 {
    let Some(layout) = layout(len) else {
        return ptr::null_mut();
    };
    // SAFETY: layout always has nonzero size. The fixture checks for null,
    // then calls bench_release in a finally block after closing the arenas.
    unsafe { alloc_zeroed(layout) }
}

/// # Safety
/// The caller owns the live allocation returned by bench_allocate(len).
/// Once called, no view or pointer to that allocation may be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bench_release(data: *mut u8, len: i32) {
    if !data.is_null()
        && let Some(layout) = layout(len)
    {
        // SAFETY: pointer and layout match that single owned allocation.
        unsafe { dealloc(data, layout) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_allocation_requires_a_bounded_size_and_aligns_empty_views() {
        assert!(bench_allocate(-1).is_null());
        assert!(bench_allocate((LIMIT + 1) as i32).is_null());
        for len in [0, 1, 65, 4096] {
            let ptr = bench_allocate(len);
            assert!(!ptr.is_null() && ptr.addr().is_multiple_of(64));
            // SAFETY: this test owns each live allocation exclusively and
            // deallocates it with the original length after the final read.
            unsafe {
                assert_eq!(bench_transfer(ptr.cast(), len, READ, 1), 0);
                assert_eq!(bench_transfer(ptr.cast(), len, WRITE, 7), 0);
                assert_eq!(bench_transfer(ptr.cast(), len, READ, 0), i64::from(len) * 7);
                bench_release(ptr, len);
            }
        }
    }

    #[test]
    fn all_modes_handle_empty_and_signed_bytes() {
        let mut data = [0, -1, -128, 127];
        assert_eq!(operation(&mut data, READ, 4), 510);
        assert_eq!(operation(&mut data, ROUND, 255), 0);
        assert_eq!(data, [-1, 0, 127, -128]);
        assert_eq!(operation(&mut data, WRITE, 128), 0);
        assert_eq!(data, [-128; 4]);
        assert_eq!(operation(&mut [], READ, 5), 0);
        assert_eq!(operation(&mut [], -1, 0), -1);
    }
}
