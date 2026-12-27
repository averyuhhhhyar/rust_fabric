//! End-to-end fixture with separate initializer modules and reentrant listeners.
mod attachments;
mod attributes;
mod client_keys;
mod components;
mod content;
mod creative;
mod custom_events;
mod data;
mod expanded;
mod interaction;
mod permissions;
mod protocol;
mod registry_sync;
mod reload;
mod rendering;
mod rules;
mod screen;
mod sections;
mod tables;
use fabric::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

static ASYNC_READY: AtomicBool = AtomicBool::new(false);

async fn ready() {
    assert_eq!(thread::current().name(), Some("rust-fabric-async"));
    ASYNC_READY.store(true, Ordering::Release);
}

#[fabric::init(
    id = "rustfabric_lifecycle",
    group = "dev.tests",
    name = "Lifecycle Probe"
)]
pub struct Lifecycle;

impl ModInitializer for Lifecycle {
    fn on_initialize() {
        use fabric::event::{ServerLifecycleEvents, ServerTickEvents};
        println!("rf:common");
        attachments::register();
        attributes::register();
        components::register();
        data::pack();
        content::register().expect("lifecycle items");
        creative::register().expect("lifecycle tabs");
        tables::register().expect("lifecycle registry tables");
        permissions::register();
        protocol::register();
        rules::register();
        registry_sync::register();
        reload::register();
        expanded::common();
        ServerLifecycleEvents::SERVER_STARTING
            .register_async(ready)
            .expect("start async test");
        ServerLifecycleEvents::SERVER_STARTING.register(|server| {
            println!("rf:starting dedicated={}", server.is_dedicated_server()?);
            Ok(())
        });
        ServerLifecycleEvents::SERVER_STARTED.register(|server| {
            assert_eq!(server.server_version()?, "26.4.1");
            assert!(server.player_names()?.is_empty());
            assert!(!server.tick_times_nanos()?.is_empty());
            let list = server.player_list()?;
            assert_eq!(list.players()?.len(), 0);
            assert!(list.player_by_name("missing-✓")?.is_none());
            println!("rf:started {}", server.player_count()?);
            Ok(())
        });
        // Immutable registry snapshots survive a same-JVM world restart.
        // Verify lazy first use and actual reuse on every subsequent start.
        let first = AtomicBool::new(true);
        ServerLifecycleEvents::SERVER_STARTED.register(move |server| {
            if let Some(motd) = server.motd()? {
                server.set_motd("Rust Fabric ✓")?;
                assert_eq!(server.motd()?.as_deref(), Some("Rust Fabric ✓"));
                server.set_motd(&motd)?;
                assert_eq!(server.motd()?, Some(motd));
            } else {
                assert!(server.is_dedicated_server()?);
            }
            let initial = first.swap(false, Ordering::Relaxed);
            let prior = fabric::minecraft::cached_blocks();
            assert_eq!(prior.is_none(), initial);
            let items = server.items()?;
            content::check(items);
            assert_eq!(fabric::minecraft::cached_blocks().is_none(), initial);
            assert_eq!(
                items.key(items.id("minecraft:diamond").unwrap()),
                "minecraft:diamond"
            );
            let blocks = server.blocks()?;
            if let Some(previous) = prior {
                assert!(std::ptr::eq(previous, blocks));
            }

            assert_eq!(
                blocks.key(blocks.id("minecraft:stone").unwrap()),
                "minecraft:stone"
            );
            assert!(std::ptr::eq(blocks, server.blocks()?));
            assert!(std::ptr::eq(items, server.items()?));
            Ok(())
        });
        let completed = std::sync::Arc::new(AtomicBool::new(false));
        let applied = std::sync::Arc::clone(&completed);
        let submitted = std::sync::Arc::new(AtomicBool::new(false));
        let reset = std::sync::Arc::clone(&submitted);
        let listeners = ServerTickEvents::END_SERVER_TICK.parallel_collect(
            move |server| {
                if submitted.swap(true, Ordering::Relaxed) {
                    return Ok(None);
                }
                Ok(Some((thread::current().id(), server.tick_count()?)))
            },
            move |server, results| {
                let current = server.tick_count()?;
                assert_eq!(
                    results,
                    [
                        (thread::current().id(), current),
                        (thread::current().id(), current + 1)
                    ]
                );
                assert!(!applied.swap(true, Ordering::Relaxed));
                Ok(())
            },
        );
        listeners.register(|&(origin, value)| {
            assert_ne!(origin, thread::current().id());
            (origin, value)
        });
        listeners.register(|&(origin, value)| {
            assert_ne!(origin, thread::current().id());
            (origin, value + 1)
        });
        ServerLifecycleEvents::SERVER_STOPPING.register(move |_| {
            expanded::check_server();
            assert!(ASYNC_READY.swap(false, Ordering::AcqRel));
            println!(
                "rf:stopping parallel={}",
                completed.swap(false, Ordering::Relaxed)
            );
            reset.store(false, Ordering::Relaxed);
            Ok(())
        });
        ServerLifecycleEvents::SERVER_STOPPED.register(|_| {
            println!("rf:stopped");
            Ok(())
        });
        let first = AtomicBool::new(true);
        ServerTickEvents::START_SERVER_TICK.register(move |_| {
            if first.swap(false, Ordering::Relaxed) {
                println!("rf:server-start-tick");
            }
            Ok(())
        });
        let first = AtomicBool::new(true);
        let checked = AtomicBool::new(false);
        ServerTickEvents::END_SERVER_TICK.register(|server| {
            assert!(server.player_count()? >= 0);
            Ok(())
        });
        ServerTickEvents::END_SERVER_TICK.register(move |server| {
            if first.swap(false, Ordering::Relaxed) {
                assert!(server.tick_count()? >= 0);
                println!("rf:server-tick");
            }
            if !checked.load(Ordering::Relaxed) && server.player_count()? > 0 {
                let names = server.player_names()?;
                let list = server.player_list()?;
                let players = list.players()?;
                assert_eq!(players.len(), names.len());
                for player in players {
                    let name = player.name()?.string()?;
                    assert!(names.contains(&name));
                    assert!(list.player_by_name(&name)?.is_some());
                    assert!(player.health()? <= player.max_health()?);
                    assert!(player.x()?.is_finite() && player.x_with_double(0.5)?.is_finite());
                    let inventory = player.inventory()?;
                    let stacks = inventory.snapshot()?;
                    assert_eq!(stacks.len(), inventory.size()? as usize);
                    assert_eq!(stacks[0], inventory.stack(0)?.snapshot()?);
                }
                checked.store(true, Ordering::Relaxed);
                println!("rf:players-ok");
            }
            Ok(())
        });
    }
}

mod physical {
    use super::*;
    use fabric::client::event::{ClientLifecycleEvents, ClientTickEvents};
    use std::{cell::Cell, rc::Rc};

    impl DedicatedServerModInitializer for Lifecycle {
        fn on_initialize_server() {
            println!("rf:dedicated");
        }
    }
    impl ClientModInitializer for Lifecycle {
        fn on_initialize_client() {
            println!("rf:client");
            client_keys::install();
            expanded::client();
            screen::install();
            interaction::install();
            sections::install();
            let async_done = std::sync::Arc::new(AtomicBool::new(false));
            let async_state = std::sync::Arc::clone(&async_done);
            ClientLifecycleEvents::CLIENT_STARTED
                .register_async_with(
                    |client| Ok(Some((thread::current().id(), client.fps()?))),
                    move |(thread_id, fps)| {
                        let state = std::sync::Arc::clone(&async_state);
                        async move {
                            assert_ne!(thread_id, thread::current().id());
                            assert!(fps >= 0);
                            state.store(true, Ordering::Release);
                        }
                    },
                )
                .expect("start owned async test");
            ClientLifecycleEvents::CLIENT_STARTED.register(|client| {
                assert!(!client.has_singleplayer_server()?);
                println!("rf:client-started");
                Ok(())
            });
            let completed = Rc::new(Cell::new(false));
            let applied = Rc::clone(&completed);
            let submitted = Cell::new(false);
            let listeners = ClientTickEvents::END_CLIENT_TICK.parallel_collect(
                move |client| {
                    if submitted.replace(true) {
                        return Ok(None);
                    }
                    Ok(Some((thread::current().id(), client.fps()?)))
                },
                move |client, results| {
                    let current = client.fps()?;
                    assert_eq!(
                        results,
                        [
                            (thread::current().id(), current),
                            (thread::current().id(), current + 1)
                        ]
                    );
                    assert!(!applied.replace(true));
                    Ok(())
                },
            );
            listeners.register(|&(origin, value)| {
                assert_ne!(origin, thread::current().id());
                (origin, value)
            });
            listeners.register(|&(origin, value)| {
                assert_ne!(origin, thread::current().id());
                (origin, value + 1)
            });
            ClientLifecycleEvents::CLIENT_STOPPING.register_local(move |_| {
                expanded::check_client();
                assert!(async_done.load(Ordering::Acquire));
                println!("rf:client-stopping parallel={}", completed.get());
                Ok(())
            });
            let first = Cell::new(true);
            ClientTickEvents::START_CLIENT_TICK.register(move |_| {
                if first.replace(false) {
                    println!("rf:client-start-tick");
                }
                Ok(())
            });
            let tick = Rc::new(Cell::new(0u64));
            let counter = Rc::clone(&tick);
            ClientTickEvents::END_CLIENT_TICK.register_local(move |_| {
                let n = counter.get() + 1;
                counter.set(n);
                if n <= 2 {
                    println!("rf:a{n}");
                }
                if n == 1 {
                    let current = Rc::clone(&counter);
                    ClientTickEvents::END_CLIENT_TICK.register_local(move |_| {
                        if current.get() <= 2 {
                            println!("rf:c{}", current.get());
                        }
                        Ok(())
                    });
                }
                Ok(())
            });
            ClientTickEvents::END_CLIENT_TICK.register_local(move |_| {
                if tick.get() <= 2 {
                    println!("rf:b{}", tick.get());
                }
                Ok(())
            });
        }
    }
}
