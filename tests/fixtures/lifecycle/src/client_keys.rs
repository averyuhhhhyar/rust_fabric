use fabric::client::{
    event::ClientTickEvents,
    keys::{Binding, Category, Context, Input, RegistrationError},
};
use std::sync::atomic::{AtomicI32, Ordering};

static STATE: AtomicI32 = AtomicI32::new(0);
#[fabric::java_export(class = "dev.tests.KeyProbe", abi = "panama")]
fn state() -> i32 {
    STATE.load(Ordering::Acquire)
}

pub(super) fn install() {
    let key = Binding::new(Input::Function(19)).category(Category::Mod);
    let pulse = key.register("rustfabric_lifecycle:pulse").unwrap();
    assert_eq!(
        key.register("rustfabric_lifecycle:pulse"),
        Err(RegistrationError::Duplicate)
    );
    assert_eq!(
        key.register("foreign:pulse"),
        Err(RegistrationError::ForeignNamespace)
    );
    let menu = key
        .context(Context::InScreen)
        .register("rustfabric_lifecycle:menu")
        .unwrap();
    let other = key
        .context(Context::All)
        .register("rustfabric_lifecycle:other")
        .unwrap();
    let unbound = Binding::new(Input::Unbound)
        .register("rustfabric_lifecycle:unbound")
        .unwrap();
    let clicks = std::cell::Cell::new(0u8);
    ClientTickEvents::END_CLIENT_TICK.register_local(move |client| {
        let mut count = clicks.get();
        while pulse.consume_click(client)? {
            count = count.checked_add(1).expect("stale click read");
        }
        if clicks.get() == 0 && count != 0 {
            use fabric::content::{
                SoundKey,
                sound::{PlayResult, Playback},
            };
            let button = SoundKey::parse("rustfabric_lifecycle:button").unwrap();
            let relay = SoundKey::parse("rustfabric_lifecycle:relay").unwrap();
            let vanilla = SoundKey::parse("minecraft:ui.button.click").unwrap();
            let silent = Playback::new(0.0, 1.0).unwrap();
            assert_eq!(
                button.play_ui(client, silent.stream_from(vanilla))?,
                PlayResult::Unavailable
            );
            assert_eq!(
                relay.play_ui(client, silent.stream_from(relay))?,
                PlayResult::Unavailable
            );
            assert_eq!(button.play_ui(client, silent)?, PlayResult::NotStarted);
            assert_eq!(
                relay.play_ui(client, silent.stream_from(vanilla))?,
                PlayResult::NotStarted
            );
        }
        clicks.set(count);
        if count != 0 {
            // No stale positive read and no reentry while the frame is borrowed.
            assert!(!pulse.consume_click(client)?);
            assert!(matches!(
                client.with_java(|_, _| pulse.consume_click(client)),
                Err(fabric::FabricError::TryLock)
            ));
            assert!(unbound.is_unbound(client)?);
            assert!(!pulse.conflicts_with(client, menu)?);
            assert_eq!(
                key.register("rustfabric_lifecycle:late"),
                Err(RegistrationError::OutsideInitializer)
            );
            let state = i32::from(count)
                | (i32::from(pulse.is_default(client)?) << 8)
                | (i32::from(pulse.conflicts_with(client, other)?) << 9)
                | (i32::from(pulse.is_down(client)?) << 10)
                | (i32::from(pulse.is_active(client)?) << 11);
            STATE.store(state, Ordering::Release);
        }
        Ok(())
    });
}
