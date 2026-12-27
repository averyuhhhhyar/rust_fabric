//! Public mod events. The game tests are ordinary Java consumers, compiled
//! against the actual interfaces packaged with this native mod.
use fabric::{Result, java::Java};
use std::sync::atomic::{AtomicI32, Ordering};

static NOTICES: AtomicI32 = AtomicI32::new(0);

#[fabric::custom_event(class = "dev.rustfabric.callbacks.Notice")]
fn announce(delta: i32) {
    NOTICES.fetch_add(delta, Ordering::Relaxed);
}

#[fabric::java_method(class = "dev.rustfabric.callbacks.Notice", name = "fire")]
fn emit(java: &mut Java, delta: i32) -> Result<()> {}

#[fabric::java_export(class = "dev.rustfabric.callbacks.Caller", name = "forward")]
fn forward(java: &mut Java, delta: i32) -> Result<i32> {
    let before = NOTICES.load(Ordering::Relaxed);
    emit(java, delta)?;
    Ok(NOTICES.load(Ordering::Relaxed).wrapping_sub(before))
}

#[fabric::custom_event(class = "dev.rustfabric.callbacks.Scale", behavior = "chain")]
fn scale(factor: i64, value: i32) -> i32 {
    value.wrapping_mul(factor as i32)
}

#[fabric::custom_event(
    class = "dev.rustfabric.callbacks.Failure",
    behavior = "invoke_all",
    exceptions = "add_suppressed"
)]
fn on_failure() {}

#[fabric::custom_event(
    class = "dev.rustfabric.callbacks.Observer",
    factory = "array",
    behavior = "all_true"
)]
fn positive(value: i32) -> bool {
    value > 0
}

#[fabric::custom_event(
    class = "dev.rustfabric.callbacks.Handled",
    factory = "direct",
    behavior = "stop_on_true",
    abi = "panama"
)]
fn handle(value: i32) -> bool {
    value == 7
}

#[fabric::custom_event(
    class = "dev.rustfabric.callbacks.Ordered",
    behavior = "chain",
    phases = "probe:first, fabric:default, probe:last",
    phase = "probe:first"
)]
fn prepend(value: i32) -> i32 {
    value.wrapping_mul(10).wrapping_add(1)
}
