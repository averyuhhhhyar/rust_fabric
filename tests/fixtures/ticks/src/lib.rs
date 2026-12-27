//! One real packaged mod with different runtime registration histories.
//! Test doubles call the generated adapter in fresh checked JVM processes.
use fabric::{
    client::event::ClientTickEvents as Ticks,
    event::{
        ServerTickEvents,
        filter::{Nether, Overworld, Player, Screen},
    },
    minecraft::client::gui::{CreativeModeInventoryScreen, InventoryScreen},
    prelude::*,
};
use std::sync::atomic::{AtomicI64, Ordering};

mod helper;

#[fabric::init(id = "ticks")]
pub struct TickChecks;

static HITS: [AtomicI64; 1024] = [const { AtomicI64::new(0) }; 1024];

fn hit(slot: usize) {
    HITS[slot].fetch_add(1, Ordering::Relaxed);
}

#[fabric::java_export(class = "dev.rustfabric.ticks.Trace", abi = "panama")]
fn hits(slot: i32) -> i64 {
    HITS.get(slot as usize)
        .map_or(-1, |value| value.load(Ordering::Relaxed))
}

impl ClientModInitializer for TickChecks {
    fn on_initialize_client() {
        let mode = std::env::var("RUST_FABRIC_TICKS").expect("test mode");
        match mode.as_str() {
            "entry" => helper::inventory(Ticks::END_CLIENT_TICK),
            "history" => history(),
            "changes" => changes(),
            "dynamic" => dynamic(),
            "nested" => nested(),
            "predicate" => predicate(),
            "repeated" => repeated(),
            "once" | "cooldown" | "phase" | "exit" => reentry(&mode),
            "sparse" => sparse(),
            "snapshot" => snapshot(),
            "parallel" => parallel(),
            "guards" => guards(),
            "shared" => shared(),
            "servers" => servers(),
            "server_guard" => server_guard(),
            "ready" => ready(),
            "ready_routes" => ready_routes(),
            _ => panic!("unknown mode"),
        }
    }
}

fn history() {
    let end = Ticks::END_CLIENT_TICK;
    end.every::<3>()
        .offset::<1>()
        .skip::<1>()
        .take::<2>()
        .cooldown::<5>()
        .register_local(|_| {
            hit(0);
            Ok(())
        });
    end.require_player()
        .changed(Player::selected_slot())
        .register_local(|_| {
            hit(1);
            Ok(())
        });
    end.require_player()
        .changed(Player::block_position())
        .register_local(|_| {
            hit(2);
            Ok(())
        });
    end.require_player()
        .changed(Player::chunk_position())
        .register_local(|_| {
            hit(3);
            Ok(())
        });
    let stable = end.when(Player::is_sneaking()).debounce::<2>();
    stable.on_enter().register_local(|_| {
        hit(4);
        Ok(())
    });
    stable.on_exit().register_local(|_| {
        hit(5);
        Ok(())
    });
    stable.on_change().register_local(|_| {
        hit(6);
        Ok(())
    });
}

fn changes() {
    let end = Ticks::END_CLIENT_TICK.require_player();
    for base in [0, 3] {
        end.changed(Player::selected_slot())
            .register_local(move |_| {
                hit(base);
                Ok(())
            });
        end.changed(Player::block_position())
            .register_local(move |_| {
                hit(base + 1);
                Ok(())
            });
        end.changed(Player::chunk_position())
            .once()
            .register_local(move |_| {
                hit(base + 2);
                Ok(())
            });
    }
    end.changed(Player::selected_slot())
        .once()
        .register_local(|_| {
            hit(6);
            Ok(())
        });
}

fn dynamic() {
    Ticks::END_CLIENT_TICK
        .when(Player::is_sneaking())
        .on_enter()
        .register_local(|_| {
            hit(0);
            if hits(0) == 1 {
                Ticks::END_CLIENT_TICK
                    .when(Player::is_sneaking())
                    .on_enter()
                    .register_local(|_| {
                        hit(1);
                        Ok(())
                    });
                for index in 2..137 {
                    Ticks::END_CLIENT_TICK
                        .when(Player::is_sprinting())
                        .register_local(move |_| {
                            hit(index);
                            Ok(())
                        });
                }
            }
            Ok(())
        });
}

fn nested() {
    for slot in 0..1024 {
        if slot % 2 == 0 {
            Ticks::END_CLIENT_TICK
                .when(Player::is_sneaking())
                .register_local(move |client| {
                    if slot == 0 {
                        client.has_singleplayer_server()?;
                    }
                    hit(slot);
                    Ok(())
                });
        } else {
            Ticks::END_CLIENT_TICK
                .when(Player::is_sprinting())
                .register_local(move |_| {
                    hit(slot);
                    Ok(())
                });
        }
    }
}

fn predicate() {
    for slot in 0..192 {
        if slot == 128 {
            Ticks::END_CLIENT_TICK
                .when(Player::is_sprinting())
                .register_local(move |_| {
                    hit(slot);
                    for late in 192..257 {
                        Ticks::END_CLIENT_TICK
                            .when(Player::is_sneaking())
                            .register_local(move |_| {
                                hit(late);
                                Ok(())
                            });
                    }
                    Ok(())
                });
        } else {
            Ticks::END_CLIENT_TICK
                .when(Player::is_sneaking())
                .register_local(move |_| {
                    hit(slot);
                    Ok(())
                });
        }
    }
}

fn repeated() {
    let sneak = Player::is_sneaking();
    Ticks::END_CLIENT_TICK
        .when(sneak & (Player::is_sprinting() | !sneak))
        .register_local(|_| {
            hit(0);
            if hits(0) == 1 {
                Ticks::END_CLIENT_TICK
                    .when(Player::is_sneaking())
                    .register_local(|_| {
                        hit(1);
                        Ok(())
                    });
            }
            Ok(())
        });
}

fn reentry(mode: &str) {
    let tick = Ticks::END_CLIENT_TICK
        .require_player()
        .when(Player::is_sprinting());
    match mode {
        "once" => tick.once().register_local(|_| {
            hit(0);
            Ok(())
        }),
        "cooldown" => tick.cooldown::<3>().register_local(|_| {
            hit(0);
            Ok(())
        }),
        "phase" => tick.every::<2>().on_change().register_local(|_| {
            hit(0);
            Ok(())
        }),
        "exit" => tick.on_exit().register_local(|client| {
            let _ = client.player().id()?;
            hit(0);
            Ok(())
        }),
        _ => unreachable!(),
    }
}

fn sparse() {
    let origin = std::thread::current().id();
    for slot in 0..1024 {
        if slot == 1023 {
            Ticks::END_CLIENT_TICK
                .when(Player::is_sneaking())
                .register(move |_| {
                    assert_eq!(std::thread::current().id(), origin);
                    hit(slot);
                    Ok(())
                });
        } else {
            Ticks::END_CLIENT_TICK
                .when(Player::is_sprinting())
                .register(move |_| {
                    hit(slot);
                    Ok(())
                });
        }
    }
}

fn snapshot() {
    Ticks::END_CLIENT_TICK.register_local(|client| {
        hit(0);
        client.has_singleplayer_server()?;
        Ok(())
    });
    Ticks::END_CLIENT_TICK
        .require_player()
        .require_world()
        .when(Player::is_sneaking())
        .register_local(|client| {
            assert_eq!(hits(0), 1);
            let _world = client.world();
            assert_eq!(client.player().id()?, 7);
            hit(1);
            Ok(())
        });
}

fn parallel() {
    let origin = std::thread::current().id();
    Ticks::END_CLIENT_TICK
        .require_player()
        .when(Player::is_sneaking())
        .register(move |client| {
            if hits(0) == 0 {
                assert_eq!(std::thread::current().id(), origin);
            }
            assert_eq!(client.player().id()?, 7);
            hit(0);
            Ok(())
        });
    Ticks::END_CLIENT_TICK
        .require_player()
        .when(Player::is_sprinting())
        .register(|client| {
            assert_eq!(client.player().id()?, 7);
            hit(1);
            Ok(())
        });
}

fn guards() {
    Ticks::END_CLIENT_TICK
        .require_world()
        .in_dimension::<Overworld>()
        .singleplayer()
        .while_focused()
        .unless(Player::is_spectator() | Player::is_in_water())
        .when(Player::is_on_ground() & !Player::is_creative())
        .when(Screen::is::<InventoryScreen>() | Screen::is::<CreativeModeInventoryScreen>())
        .when_rust(|client| client.has_singleplayer_server())
        .register(|_| {
            hit(0);
            Ok(())
        });
    Ticks::END_CLIENT_TICK.multiplayer().once().register(|_| {
        hit(1);
        Ok(())
    });
}

fn shared() {
    let end = Ticks::END_CLIENT_TICK;
    end.singleplayer().register_local(|_| {
        hit(0);
        Ok(())
    });
    end.multiplayer().register_local(|_| {
        hit(1);
        Ok(())
    });
    end.in_dimension::<Overworld>().register_local(|_| {
        hit(2);
        Ok(())
    });
    end.in_dimension::<Nether>().register_local(|_| {
        hit(3);
        Ok(())
    });
}

struct Due;

impl fabric::event::filter::ServerTickPredicate for Due {
    const CLASS: &'static str = "dev.rustfabric.ticks.ServerGuard";
    const METHOD: &'static str = "due";
}

fn server_guard() {
    ready();
    let due = ServerTickEvents::END_SERVER_TICK.when_java::<Due>();
    due.register_local(move |_| {
        hit(5);
        if hits(5) == 1 {
            for _ in 0..65 {
                due.register_local(|_| {
                    hit(6);
                    Ok(())
                });
            }
        }
        Ok(())
    });
}

// Keep phase tests on the start event. The end event then uses exactly
// the same predicate and readiness plan as WorldEdit, including in ready()
// where a retained predicate must not run before it is registered.
fn servers() {
    ServerTickEvents::START_SERVER_TICK
        .every::<2>()
        .register_local(|_| {
            hit(0);
            Ok(())
        });
    ServerTickEvents::START_SERVER_TICK
        .once()
        .register_local(|_| {
            hit(1);
            Ok(())
        });
}

static LEFT: fabric::tasks::Ready = fabric::tasks::Ready::new();
static RIGHT: fabric::tasks::Ready = fabric::tasks::Ready::new();
thread_local! {
    static REPLIES: [fabric::tasks::BoundedTasks<usize>; 2] = [
        fabric::tasks::BoundedTasks::new(2).notify(&LEFT),
        fabric::tasks::BoundedTasks::new(2).notify(&RIGHT),
    ];
}

// Grow across mask boundaries while outer callbacks still hold their prefix.
fn ready_routes() {
    let tick = Ticks::START_CLIENT_TICK;
    tick.when_ready(&LEFT).register_local(move |client| {
        hit(0);
        let range = match hits(0) {
            1 => 1..64,
            2 => 64..65,
            3 => 65..1024,
            _ => return Ok(()),
        };
        for slot in range {
            if slot % 3 == 1 {
                tick.register_local(move |_| {
                    hit(slot);
                    Ok(())
                });
            } else {
                let signal = if slot % 3 == 0 { &LEFT } else { &RIGHT };
                tick.when_ready(signal).register_local(move |_| {
                    hit(slot);
                    Ok(())
                });
            }
        }
        client.has_singleplayer_server()?;
        Ok(())
    });
}

fn ready() {
    for (index, signal) in [&LEFT, &RIGHT].into_iter().enumerate() {
        ServerTickEvents::END_SERVER_TICK
            .when_ready(signal)
            .register_local(move |_| {
                hit(index);
                REPLIES.with(|queues| {
                    for result in queues[index].drain_ready() {
                        hit(result);
                    }
                });
                Ok(())
            });
    }
}

#[fabric::java_export(class = "dev.rustfabric.ticks.Trace", abi = "panama")]
fn submit(command: i32) -> i32 {
    REPLIES.with(|queues| match command {
        0 | 1 => {
            let index = command as usize;
            queues[index].try_submit_cpu(move || index + 2).unwrap();
        }
        2 => queues[0].cancel_all(),
        3 => {
            let originating = std::thread::current().id();
            queues[0]
                .try_submit_async(async move {
                    assert_ne!(originating, std::thread::current().id());
                    4
                })
                .unwrap();
        }
        _ => {}
    });
    i32::from(LEFT.is_ready()) + 2 * i32::from(RIGHT.is_ready())
}
