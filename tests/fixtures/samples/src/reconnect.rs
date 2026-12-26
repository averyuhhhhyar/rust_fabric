//! Two integrated-server sessions in one real client. An unscoped observer
//! spans both sessions. A connection-specific worker and its waiting input
//! must be dropped at each disconnect, before the next player exists.
use super::{ClientTickEvents, Player, add};

struct Running(usize);

impl Drop for Running {
    fn drop(&mut self) {
        add(self.0 + 1, 1);
    }
}

async fn watch(slot: usize, health: f32) {
    assert!(health.is_finite());
    let _running = Running(slot);
    add(slot, 1);
    std::future::pending::<()>().await;
}

pub(super) fn install() {
    use fabric::client::event::{ClientConfigurationConnectionEvents, ClientPlayConnectionEvents};

    use fabric::event::{ServerConfigurationConnectionEvents, ServerPlayConnectionEvents};

    // Compare live access with Java's independent isSameThread observation
    // on both sides of this integrated-server connection.
    fn record(slot: usize, access: fabric::Result<()>) -> fabric::Result<()> {
        add(6 + slot, 1);
        if access.is_err() {
            add(16 + slot, 1);
        }
        Ok(())
    }
    ClientConfigurationConnectionEvents::INIT
        .register_local(|_, source| record(0, source.with_java(|_, _| Ok(()))));
    ClientConfigurationConnectionEvents::START
        .register_local(|_, source| record(1, source.with_java(|_, _| Ok(()))));
    ClientConfigurationConnectionEvents::COMPLETE
        .register_local(|_, source| record(2, source.with_java(|_, _| Ok(()))));
    ClientPlayConnectionEvents::INIT
        .register_local(|_, source| record(3, source.with_java(|_, _| Ok(()))));
    ClientPlayConnectionEvents::JOIN
        .register_local(|_, _, source| record(4, source.with_java(|_, _| Ok(()))));
    ServerConfigurationConnectionEvents::BEFORE_CONFIGURE
        .register_local(|_, source| record(5, source.with_java(|_, _| Ok(()))));
    ServerConfigurationConnectionEvents::CONFIGURE
        .register_local(|_, source| record(6, source.with_java(|_, _| Ok(()))));
    ServerPlayConnectionEvents::INIT
        .register_local(|_, source| record(7, source.with_java(|_, _| Ok(()))));
    ServerPlayConnectionEvents::JOIN
        .register_local(|_, _, source| record(8, source.with_java(|_, _| Ok(()))));

    thread_local! {
        static LOCAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    // Register the ordinary listener first. The local one still leads and
    // the notification stays on the invoking thread, including Netty.
    ClientPlayConnectionEvents::DISCONNECT.register(|_, _| {
        assert!(LOCAL.replace(false));
        add(5, 1);
        Ok(())
    });
    ClientPlayConnectionEvents::DISCONNECT.register_local(|_, source| {
        assert!(!LOCAL.replace(true));
        add(4, 1);
        record(9, source.with_java(|_, _| Ok(())))
    });
    let health = ClientTickEvents::END_CLIENT_TICK
        .require_player()
        .snapshot(Player::health());
    health
        .ordered()
        .queue::<1>()
        .cancel_on_disconnect()
        .register_async(|value| watch(0, value))
        .unwrap();
    health
        .skip_if_busy()
        .register_async(|value| watch(2, value))
        .unwrap();
}
