//! Live registration slots can outnumber predicate groups by a wide margin.
//! Exercise the native word boundary with the real projected adapter.
use super::{ClientTickEvents, InventorySnapshot, Player, add};

struct Done;
impl Drop for Done {
    fn drop(&mut self) {
        add(6, 1);
    }
}

async fn block(slot: usize, slots: InventorySnapshot) {
    let _done = Done;
    add(slot, i64::from(slots[1].count()));
    std::future::pending::<()>().await;
}

fn scopes() {
    use fabric::client::event::ClientPlayConnectionEvents;
    use std::cell::Cell;

    // If a user observer fails, cancellation must already have run.
    let owner = std::thread::current().id();
    ClientPlayConnectionEvents::DISCONNECT.register_local(move |_, client| {
        if owner != std::thread::current().id() {
            assert!(client.player().is_err());
            assert!(client.with_java(|_, _| Ok(())).is_err());
            return Ok(());
        }
        if let Some(player) = client.player()? {
            let _ = player.id()?;
        }
        Ok(())
    });
    let tick = ClientTickEvents::END_CLIENT_TICK.require_player();
    let attached = Cell::new(false);
    tick.register_local(move |client| {
        if !attached.replace(true) {
            tick.when(Player::is_creative())
                .snapshot(Player::health())
                .max_concurrency::<2>()
                .cancel_on_disconnect()
                .register_async(|health| async move {
                    let _done = Done;
                    add(2, (health * 4.0) as i64);
                    std::future::pending::<()>().await;
                })
                .unwrap();
        }
        let id = client.player().id()?;
        // The getter can suspend this live view during a network disconnect.
        assert_eq!(client.player().id()?, id);
        client.with_java(|_, _| Ok(()))?;
        add(0, i64::from(id));
        Ok(())
    });
    tick.snapshot(Player::inventory())
        .max_concurrency::<4>()
        .skip_if_busy()
        .cancel_on_disconnect()
        .register_async(|slots| block(1, slots))
        .unwrap();
    tick.snapshot(Player::inventory()).register_local(|slots| {
        add(3, i64::from(slots[1].count()));
        Ok(())
    });
}

fn network() {
    use fabric::client::event::ClientPlayConnectionEvents;
    use std::cell::Cell;

    thread_local! {
        static PHASE: Cell<u8> = const { Cell::new(0) };
    }
    let registering = std::thread::current().id();
    let disconnect = ClientPlayConnectionEvents::DISCONNECT;
    // Even when registered earlier, ordinary callbacks follow local ones.
    // Neither automatic parallelism nor thread-local registration can move
    // this sequence away from the original network thread.
    disconnect.register(|_, _| {
        assert_eq!(PHASE.replace(3), 2);
        Ok(())
    });
    disconnect.register_local(move |_, client| {
        assert_ne!(std::thread::current().id(), registering);
        assert_eq!(PHASE.replace(1), 0);
        assert!(client.with_java(|_, _| Ok(())).is_err());
        assert!(client.player().is_err());
        Ok(())
    });
    disconnect.register_local(|_, _| {
        assert_eq!(PHASE.replace(2), 1);
        Ok(())
    });
    disconnect.register(|_, _| {
        assert_eq!(PHASE.replace(0), 3);
        add(7, 1);
        Ok(())
    });
}

// The last published slot and the first Rust-only slot are adjacent. Keep
// the next event's first bit busy to detect a read past the first bitset.
fn wide() {
    let start = ClientTickEvents::START_CLIENT_TICK.require_player();
    let never = Player::is_creative() & !Player::is_creative();
    for _ in 0..1023 {
        start
            .when(never)
            .register_local(|_| panic!("contradiction"));
    }
    start
        .when(Player::is_sneaking())
        .snapshot(Player::inventory())
        .ordered()
        .queue::<1>()
        .cancel_on_disconnect()
        .register_async(|slots| block(1, slots))
        .unwrap();
    start
        .when(Player::is_sprinting())
        .snapshot(Player::inventory())
        .skip_if_busy()
        .cancel_on_disconnect()
        .register_async(|slots| block(3, slots))
        .unwrap();
    ClientTickEvents::END_CLIENT_TICK
        .require_player()
        .snapshot(Player::inventory())
        .skip_if_busy()
        .cancel_on_disconnect()
        .register_async(|slots| block(2, slots))
        .unwrap();
}

pub(super) fn install() {
    if std::env::var("RUST_FABRIC_TICKS").as_deref() == Ok("wide") {
        wide();
        return;
    }
    if std::env::var("RUST_FABRIC_TICKS").as_deref() == Ok("scopes") {
        scopes();
        return;
    }
    let tick = ClientTickEvents::END_CLIENT_TICK.require_player();
    if std::env::var("RUST_FABRIC_TICKS").as_deref() == Ok("peer_history") {
        tick.changed(Player::selected_slot())
            .snapshot(Player::health())
            .skip_if_busy()
            .cancel_on_disconnect()
            .register_async(|_| async { add(0, 1) })
            .unwrap();
        tick.once()
            .snapshot(Player::health())
            .skip_if_busy()
            .cancel_on_disconnect()
            .register_async(|_| async { add(1, 1) })
            .unwrap();
        tick.once().register_local(|_| {
            add(2, 1);
            Ok(())
        });
        return;
    }
    if matches!(
        std::env::var("RUST_FABRIC_TICKS").as_deref(),
        Ok("network" | "replacement")
    ) {
        // Cancellation must recover the default listener's busy bit too.
        network();
        tick.snapshot(Player::inventory())
            .cancel_on_disconnect()
            .register_async(|slots| block(1, slots))
            .unwrap();
        return;
    }
    let start = ClientTickEvents::START_CLIENT_TICK.require_player();
    if std::env::var("RUST_FABRIC_TICKS").as_deref() == Ok("backlog") {
        // Stop observers run after cleanup, even if registered first.
        fabric::client::event::ClientLifecycleEvents::CLIENT_STOPPING.register_local(|client| {
            if let Some(player) = client.player()? {
                let _ = player.id()?;
            }
            Ok(())
        });
        tick.snapshot(Player::inventory())
            .ordered()
            .queue::<1>()
            .register_async(|slots| block(1, slots))
            .unwrap();
        tick.snapshot(Player::position())
            .keep_latest()
            .register_async(|position| async move {
                let _done = Done;
                add(2, super::coordinates(position));
                std::future::pending::<()>().await;
            })
            .unwrap();
        return;
    }
    // Slot zero registers slot 64 after selection. The first event reenters
    // from getInventory() after the outer once() has reserved its delivery.
    tick.when(Player::is_sneaking())
        .once()
        .register_local(move |_| {
            add(0, 1);
            // Slot 64 uses the default policy after a nested registration.
            tick.when(Player::is_creative())
                .snapshot(Player::inventory())
                .cancel_on_disconnect()
                .register_async(|slots| block(4, slots))
                .unwrap();
            Ok(())
        });
    let never = Player::is_creative() & !Player::is_creative();
    for _ in 1..31 {
        tick.when(never).register_local(|_| panic!("contradiction"));
    }
    let active = tick.when(Player::is_sneaking());
    active
        .snapshot(Player::inventory())
        .skip_if_busy()
        .cancel_on_disconnect()
        .register_async(|slots| block(1, slots))
        .unwrap();
    tick.when(Player::is_sprinting())
        .snapshot(Player::inventory())
        .max_concurrency::<2>()
        .cancel_on_disconnect()
        .register_async(|slots| block(3, slots))
        .unwrap();
    for _ in 33..63 {
        tick.when(never).register_local(|_| panic!("contradiction"));
    }
    active
        .snapshot(Player::inventory())
        .skip_if_busy()
        .cancel_on_disconnect()
        .register_async(|slots| block(2, slots))
        .unwrap();
    for _ in 0..31 {
        start
            .when(never)
            .register_local(|_| panic!("contradiction"));
    }
    start
        .snapshot(Player::inventory())
        .skip_if_busy()
        .cancel_on_disconnect()
        .register_async(|slots| block(5, slots))
        .unwrap();
}
