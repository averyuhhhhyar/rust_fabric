//! Exercise filtered decisions, registration order and changing listener lists.
use fabric::{
    event::{AttackBlockCallback, UseBlockCallback, UseItemCallback},
    minecraft::{InteractionHand, InteractionResult::*},
    prelude::*,
};
use std::sync::atomic::{AtomicI64, Ordering};

#[fabric::init(id = "actions")]
pub struct Actions;

static HITS: [AtomicI64; 137] = [const { AtomicI64::new(0) }; 137];

fn hit(slot: usize) -> i64 {
    HITS[slot].fetch_add(1, Ordering::Relaxed)
}

#[fabric::java_export(class = "dev.rustfabric.actions.Trace", abi = "panama")]
fn hits(slot: i32) -> i64 {
    HITS.get(slot as usize)
        .map_or(-1, |v| v.load(Ordering::Relaxed))
}

fn register_late() {
    for slot in 4..134 {
        UseItemCallback::EVENT
            .off_hand()
            .client_side()
            .register(move |_, _, hand| {
                assert_eq!(hand, InteractionHand::OffHand);
                hit(slot);
                Ok(Pass)
            });
    }
    UseItemCallback::EVENT
        .main_hand()
        .server_side()
        .register(|_, _, _| {
            hit(3);
            Ok(Fail)
        });
    UseItemCallback::EVENT
        .server_side()
        .main_hand()
        .register(|_, _, _| panic!("a non-pass decision must stop dispatch"));
}

fn held() {
    use fabric::event::{HeldItems, ServerLifecycleEvents};

    static TOOLS: HeldItems<1> = HeldItems::new();
    static WANDS: HeldItems<2> = HeldItems::new();
    #[cfg(feature = "held-game")]
    {
        use fabric::server::commands::{self, Command};
        hit(67);
        commands::register(
            Command::new("/rf_items", |ctx, _, mode| {
                let accepted = match mode {
                    "publish" => {
                        ctx.publish_items(&TOOLS, ["minecraft:wooden_axe"])?
                            && ctx.publish_items(&WANDS, ["minecraft:stick"])?
                    }
                    "no-tools" => ctx.publish_items(&TOOLS, std::iter::empty::<String>())?,
                    "override" => {
                        ctx.with_level("minecraft:the_nether", |other| {
                            other.publish_items(&TOOLS, ["minecraft:stick"])
                        })? == Some(false)
                    }
                    "foreign" => !ctx.publish_items(&TOOLS, ["minecraft:stick"])?,
                    "missing" => !ctx.publish_items(&TOOLS, ["rustfabric:not_registered"])?,
                    "forget" => {
                        ctx.forget_items(&TOOLS)?;
                        true
                    }
                    "clear" => {
                        ctx.clear_published_items(&WANDS)?;
                        true
                    }
                    _ => false,
                };
                Ok(i32::from(accepted))
            })
            .public(),
        )
        .unwrap();
    }
    let action = UseItemCallback::EVENT.server_side().main_hand();
    let mode = if cfg!(feature = "held-game") {
        None
    } else {
        std::env::var("RUST_FABRIC_TICKS").ok()
    };
    let listeners = if mode.as_deref() == Some("held-one") {
        1
    } else {
        65
    };
    let late = mode.as_deref() == Some("held-late");
    for index in 0..listeners {
        action.held_in(&TOOLS).register_local(move |_, _, hand| {
            assert_eq!(hand, InteractionHand::MainHand);
            if hit(index) == 0 && index == 0 && late {
                UseItemCallback::EVENT.register_local(|_, _, _| {
                    hit(65);
                    Ok(Fail)
                });
            }
            Ok(Pass)
        });
    }
    if matches!(
        mode.as_deref(),
        Some("held-one" | "held-many" | "held-late")
    ) {
        return;
    }
    action.held_in(&WANDS).register_local(|_, _, _| {
        hit(65);
        Ok(Fail)
    });
    action
        .held_in(&WANDS)
        .register_local(|_, _, _| panic!("short circuit"));
    ServerLifecycleEvents::SERVER_STOPPED.register_local(|_| {
        hit(66);
        Ok(())
    });
}

impl ModInitializer for Actions {
    fn on_initialize() {
        if cfg!(feature = "held") {
            held();
            return;
        }
        UseItemCallback::EVENT
            .server_side()
            .main_hand()
            .register_local(|_, _, hand| {
                assert_eq!(hand, InteractionHand::MainHand);
                if hit(0) == 0 {
                    register_late();
                }
                Ok(Pass)
            });
        UseItemCallback::EVENT
            .main_hand()
            .server_side()
            .register(|_, _, _| {
                hit(1);
                Ok(Pass)
            });
        UseItemCallback::EVENT
            .server_side()
            .off_hand()
            .register(|_, _, hand| {
                assert_eq!(hand, InteractionHand::OffHand);
                hit(2);
                Ok(SuccessServer)
            });
        UseItemCallback::EVENT
            .server_side()
            .off_hand()
            .register(|_, _, _| panic!("a non-pass decision must stop dispatch"));
        AttackBlockCallback::EVENT
            .server_side()
            .main_hand()
            .register(|_, _, _, _, _| {
                hit(134);
                Ok(Fail)
            });
        UseBlockCallback::EVENT
            .off_hand()
            .register(|_, _, hand, _| {
                assert_eq!(hand, InteractionHand::OffHand);
                hit(135);
                Ok(Pass)
            });
        UseBlockCallback::EVENT.register(|_, _, _, _| {
            hit(136);
            Ok(Consume)
        });
    }
}
