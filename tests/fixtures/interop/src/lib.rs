//! Isolated JVM checks and measurements. Only the harness loads these symbols.
#[cfg(feature = "bench")]
mod bench;
#[cfg(feature = "vertices")]
mod vertices;

use fabric::client::event::ClientTickEvents;
use fabric::prelude::*;
use jni::{
    EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    jni_mangle,
    objects::{JByteArray, JClass},
};
use std::{cell::Cell, hint::black_box};
use std::{
    sync::atomic::{AtomicBool, AtomicI64, Ordering},
    thread,
};

static WORKER_CALLS: AtomicI64 = AtomicI64::new(0);
static FAIL_WORKER: AtomicBool = AtomicBool::new(false);

thread_local! {
    static CALLS: Cell<i64> = const { Cell::new(0) };
    static MODE: Cell<i32> = const { Cell::new(0) };
}

#[fabric::init(id = "interop")]
pub struct Interop;

impl ClientModInitializer for Interop {
    fn on_initialize_client() {
        let listeners = MODE.get();
        MODE.set(0);
        if let Ok(mode) = std::env::var("RUST_FABRIC_PROBE") {
            let getter = mode == "read";
            let heavy = mode.starts_with("heavy");
            for i in 0..listeners {
                let work = move |client: &fabric::minecraft::client::Minecraft<'_, '_>| {
                    if getter {
                        black_box(client.has_singleplayer_server()?);
                    }
                    let mut value = black_box(f64::from(i));
                    if heavy {
                        for _ in 0..200_000 {
                            value = value * 1.000001 + 0.125;
                        }
                    }
                    black_box(value);
                    Ok(())
                };
                if mode == "heavy-local" {
                    ClientTickEvents::END_CLIENT_TICK.register_local(work);
                } else {
                    ClientTickEvents::END_CLIENT_TICK.register(work);
                }
            }
            return;
        }
        if listeners < 0 {
            let origin = thread::current().id();
            if listeners < -1 {
                // A worker's getter fires START_CLIENT_TICK synchronously.
                // Both dispatch routes must run inline during that getter.
                let nested = ClientTickEvents::START_CLIENT_TICK.parallel_collect(
                    |_| Ok(Some(())),
                    move |_, ids| {
                        assert_eq!(ids, [origin, origin]);
                        Ok(())
                    },
                );
                for _ in 0..2 {
                    nested.register(|_| thread::current().id());
                    ClientTickEvents::START_CLIENT_TICK.register(move |_| {
                        assert_eq!(thread::current().id(), origin);
                        Ok(())
                    });
                }
            }
            for i in 0..listeners.unsigned_abs() {
                ClientTickEvents::END_CLIENT_TICK.register(move |client| {
                    assert_eq!(thread::current().id() == origin, listeners == -1);
                    assert!(!client.has_singleplayer_server()?);
                    if i == 0 && FAIL_WORKER.load(Ordering::Relaxed) {
                        panic!("deliberate worker failure");
                    }
                    WORKER_CALLS.fetch_add(1, Ordering::Relaxed);
                    Ok(())
                });
            }
            return;
        }
        for i in 0..listeners {
            ClientTickEvents::END_CLIENT_TICK.register_local(move |client| {
                CALLS.set(CALLS.get().wrapping_add(1));
                if i == 0 {
                    match MODE.get() {
                        1 => {
                            // The raw callback has exclusive access. Both a scalar read
                            // and a reference getter must fail without invoking JNI.
                            client.with_java(|_, _| {
                                assert!(matches!(
                                    client.has_singleplayer_server(),
                                    Err(jni::errors::Error::TryLock)
                                ));
                                assert!(matches!(
                                    client.player(),
                                    Err(jni::errors::Error::TryLock)
                                ));
                                Ok(())
                            })?;
                            assert!(client.player()?.is_none());
                            ClientTickEvents::START_CLIENT_TICK.register(|_| {
                                CALLS.set(CALLS.get().wrapping_add(1));
                                Ok(())
                            });
                        }
                        2 => {
                            // Repeatedly create and release a JNI local ref in a single frame.
                            for _ in 0..100_000 {
                                assert!(client.player()?.is_some());
                            }
                        }
                        3 => {
                            black_box(client.has_singleplayer_server()?);
                        }
                        4 => panic!("deliberate Rust listener failure"),
                        6 => {
                            ClientTickEvents::START_CLIENT_TICK.register_local(|_| {
                                CALLS.set(CALLS.get().wrapping_add(1));
                                Ok(())
                            });
                            black_box(client.has_singleplayer_server()?);
                        }
                        _ => {}
                    }
                }
                Ok(())
            });
        }
    }
}

#[jni_mangle("dev.rustfabric.interop.Harness")]
pub fn configure(_: EnvUnowned<'_>, _: JClass<'_>, mode: i32) {
    MODE.set(mode);
    CALLS.set(0);
    WORKER_CALLS.store(0, Ordering::Relaxed);
    FAIL_WORKER.store(mode == 5, Ordering::Relaxed);
}

#[jni_mangle("dev.rustfabric.interop.Harness")]
pub fn calls(_: EnvUnowned<'_>, _: JClass<'_>) -> i64 {
    CALLS.get() + WORKER_CALLS.load(Ordering::Relaxed)
}

// SAFETY: the harness declares this symbol as (int) -> int.
#[unsafe(no_mangle)]
pub extern "C" fn interop_step(value: i32) -> i32 {
    value.wrapping_mul(31).wrapping_add(1)
}

#[jni_mangle("dev.rustfabric.interop.Harness")]
pub fn step(_: EnvUnowned<'_>, _: JClass<'_>, value: i32) -> i32 {
    interop_step(value)
}

fn sum_bytes(data: &[u8]) -> i64 {
    data.iter().map(|&b| i64::from(b)).sum()
}

/// # Safety
/// The harness must keep the 4096-byte segment alive and read-only for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn interop_sum(data: *const u8) -> i64 {
    // SAFETY: the harness holds the confined arena open and passes exactly 4096 bytes.
    sum_bytes(unsafe { std::slice::from_raw_parts(data, 4096) })
}

#[jni_mangle("dev.rustfabric.interop.Harness")]
pub fn sum<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    data: JByteArray<'local>,
) -> i64 {
    env.with_env(|env| env.convert_byte_array(&data).map(|bytes| sum_bytes(&bytes)))
        .resolve::<ThrowRuntimeExAndDefault>()
}

// A panic payload may run arbitrary code when dropped at the native boundary.
#[fabric::java_export(class = "dev.rustfabric.interop.FailureProbe", abi = "panama")]
fn payload(trigger: i32) -> i32 {
    static DROPS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
    struct Failure;
    impl Drop for Failure {
        fn drop(&mut self) {
            DROPS.fetch_add(1, Ordering::Relaxed);
            panic!("deliberate panic in Panama payload destructor");
        }
    }
    if trigger != 0 {
        std::panic::panic_any(Failure);
    }
    DROPS.load(Ordering::Relaxed)
}
