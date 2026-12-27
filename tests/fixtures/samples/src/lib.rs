//! Entry-time snapshots from compiler-selected Rust registrations.
use fabric::{
    client::event::ClientTickEvents,
    event::filter::Player,
    minecraft::{InventorySnapshot, cached_items},
    prelude::*,
};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
};

mod admission;
mod reconnect;

#[fabric::init(id = "samples")]
pub struct Samples;

static TOTALS: [AtomicI64; 26] = [const { AtomicI64::new(0) }; 26];

fn add(slot: usize, value: i64) {
    TOTALS[slot].fetch_add(value, Ordering::Release);
}

#[fabric::java_export(class = "dev.rustfabric.samples.Trace", abi = "panama")]
fn total(slot: i32) -> i64 {
    TOTALS
        .get(slot as usize)
        .map_or(-1, |value| value.load(Ordering::Acquire))
}

impl ClientModInitializer for Samples {
    fn on_initialize_client() {
        if cfg!(feature = "reconnect") {
            reconnect::install();
        } else if cfg!(feature = "admission") {
            admission::install();
        } else if cfg!(feature = "mixed") {
            match std::env::var("RUST_FABRIC_TICKS").as_deref() {
                Ok("vitals") => health_changes(),
                Ok("vectors") => vector_changes(),
                _ => mixed(),
            }
        } else if cfg!(feature = "pending") {
            pending();
        } else if cfg!(feature = "motion") {
            ClientTickEvents::END_CLIENT_TICK
                .require_player()
                .when(Player::is_sneaking())
                .snapshot(Player::position())
                .register(|position| {
                    add(0, coordinates(position));
                    Ok(())
                });
        } else {
            ClientTickEvents::END_CLIENT_TICK
                .require_player()
                .snapshot(Player::inventory())
                .register(read_inventory);
        }
    }
}

fn read_inventory(slots: InventorySnapshot) -> fabric::Result<()> {
    assert_eq!(slots.len(), 2);
    assert!(slots[0].is_empty());
    if cfg!(feature = "identity") {
        assert_eq!(slots[0].item(), None);
        let keys = cached_items().expect("inventory identifiers initialized the catalog");
        assert_eq!(keys.key(slots[1].item().unwrap()), "demo:custom");
        add(0, 1);
    } else {
        add(0, i64::from(slots[1].count()));
    }
    Ok(())
}

fn coordinates([x, y, z]: [f64; 3]) -> i64 {
    assert_eq!(y.to_bits(), (-0.0_f64).to_bits());
    assert_eq!(z, x + 0.25);
    x as i64
}

fn health_changes() {
    let tick = ClientTickEvents::END_CLIENT_TICK.require_player();
    let health = Player::health();
    let attached = std::cell::Cell::new(false);
    tick.changed(health)
        .snapshot(health)
        .register_local(move |value| {
            add(0, 1);
            TOTALS[1].store(i64::from(value.to_bits()), Ordering::Release);
            // Begin the second listener's baseline on the next source tick.
            if !attached.replace(true) {
                tick.changed(health)
                    .every::<2>()
                    .snapshot(health)
                    .register_local(|sample| {
                        add(2, 1);
                        TOTALS[3].store(i64::from(sample.to_bits()), Ordering::Release);
                        Ok(())
                    });
            }
            Ok(())
        });
}

fn vector_changes() {
    fn record(slot: usize, vector: [f64; 3]) {
        add(slot, 1);
        for (offset, component) in vector.into_iter().enumerate() {
            TOTALS[slot + 1 + offset].store(component.to_bits() as i64, Ordering::Release);
        }
    }
    let tick = ClientTickEvents::END_CLIENT_TICK.require_player();
    let position = Player::position();
    let velocity = Player::velocity();
    let installed = std::cell::Cell::new(false);
    tick.changed(position)
        .snapshot((velocity, position))
        .register_local(move |(motion, point)| {
            record(0, point);
            TOTALS[4].store(motion[2].to_bits() as i64, Ordering::Release);
            if !installed.replace(true) {
                // The next invocation starts an independent baseline in both mask words.
                for _ in 0..65 {
                    tick.changed(velocity)
                        .snapshot(velocity)
                        .register_local(|value| {
                            record(5, value);
                            Ok(())
                        });
                }
            }
            Ok(())
        });
}

fn mixed() {
    let tick = ClientTickEvents::END_CLIENT_TICK.require_player();
    // The mock getId() can mutate both the old player's data and the
    // client's player and world. Later readers must retain the entry data.
    tick.require_world().register_local(|client| {
        let _ = client.world();
        let _ = client.player().id()?;
        add(0, 1);
        Ok(())
    });

    let inventory = tick.when(Player::is_sneaking());
    let shared = Rc::new(RefCell::new(None));
    let first = Rc::clone(&shared);
    inventory
        .snapshot((
            Player::position(),
            Player::velocity(),
            Player::health(),
            Player::inventory(),
        ))
        .register_local(move |(position, velocity, health, slots)| {
            let value = coordinates(position);
            assert_eq!(velocity, [value as f64 + 100.0, -2.5, f64::from_bits(1)]);
            assert_eq!(health, value as f32 * 0.25);
            assert_eq!(i64::from(slots[1].count()), value);
            assert_eq!(slots[1].name(), "Pick ⛏ 🟨");
            *first.borrow_mut() = Some(Arc::downgrade(&slots));
            add(1, value);
            Ok(())
        });
    for _ in 0..65 {
        let shared = Rc::clone(&shared);
        inventory
            .snapshot(Player::inventory())
            .register_local(move |slots| {
                let previous = shared.borrow().as_ref().unwrap().upgrade().unwrap();
                assert!(Arc::ptr_eq(&slots, &previous));
                add(4, i64::from(slots[1].count()));
                Ok(())
            });
    }
    tick.when(Player::is_sprinting())
        .snapshot((Player::velocity(), Player::position()))
        .register(|(velocity, position)| {
            assert_eq!(velocity[0], position[0] + 100.0);
            add(2, coordinates(position));
            Ok(())
        });
    tick.when(Player::is_on_ground())
        .snapshot(Player::position())
        .register(|position| {
            add(5, coordinates(position));
            Ok(())
        });
    tick.when(Player::is_creative())
        .snapshot(Player::health())
        .register(|health| {
            add(3, (health * 4.0) as i64);
            Ok(())
        });
}

fn pending() {
    struct Notice;
    impl Drop for Notice {
        fn drop(&mut self) {
            add(1, 1);
        }
    }
    let origin = std::thread::current().id();
    let work = move |inventory: InventorySnapshot| async move {
        let _notice = Notice;
        assert_ne!(origin, std::thread::current().id());
        add(0, i64::from(inventory[1].count()));
        std::future::pending::<()>().await;
    };
    let listener = ClientTickEvents::END_CLIENT_TICK
        .require_player()
        .snapshot(Player::inventory());
    if cfg!(feature = "gated") {
        listener.skip_if_busy().register_async(work).unwrap();
    } else {
        listener.register_async(work).unwrap();
    }
}
