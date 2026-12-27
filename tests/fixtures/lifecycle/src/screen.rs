//! Arm on the game thread for exactly one detached screen's init and resize.
//! Other screens, including the test menus, keep their ordinary decisions.
use fabric::client::event::{ScreenEvents, ScreenKeyboardEvents, ScreenMouseEvents};
use std::cell::Cell;
use std::sync::Once;

thread_local! {
    static TRACE: Cell<Option<i32>> = const { Cell::new(None) };
}

#[fabric::java_export(class = "dev.tests.ScreenProbe", abi = "panama")]
fn trace(enable: bool) -> i32 {
    TRACE.replace(enable.then_some(0)).unwrap_or_default()
}

fn step(id: i32) {
    TRACE.set(TRACE.get().map(|n| n * 10 + id));
}

pub(super) fn install() {
    ScreenEvents::BEFORE_INIT.register(|_, _, _, _| {
        if TRACE.get().is_some() {
            step(1);
            // Install a previously absent factory while installing this
            // screen. It first belongs to the next Fabric event cohort.
            static LATE: Once = Once::new();
            LATE.call_once(|| {
                ScreenEvents::BEFORE_TICK.register(|_| {
                    step(7);
                    Ok(())
                });
            });
        }
        Ok(())
    });
    ScreenKeyboardEvents::ALLOW_CHAR_TYPE.register(|_, event| {
        if TRACE.get().is_none() {
            return Ok(true);
        }
        step(2);
        assert_eq!(event.codepoint()?, 0x1f980);
        Ok(false)
    });
    ScreenKeyboardEvents::ALLOW_CHAR_TYPE.register(|_, _| {
        step(3);
        Ok(true)
    });
    ScreenMouseEvents::AFTER_MOUSE_SCROLL.register(|_, x, y, h, v, consumed| {
        if TRACE.get().is_none() {
            return Ok(false);
        }
        step(4);
        assert_eq!(x.to_bits(), (-0.0_f64).to_bits());
        assert_eq!(y.to_bits(), 1.0_f64.to_bits() - 1);
        assert_eq!(h.to_bits(), 1);
        assert_eq!(v, 42.125);
        Ok(!consumed)
    });
    ScreenMouseEvents::AFTER_MOUSE_SCROLL.register(|_, _, _, _, _, consumed| {
        if TRACE.get().is_some() {
            step(5);
            assert!(consumed);
        }
        Ok(false)
    });
}
