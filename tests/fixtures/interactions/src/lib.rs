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

impl ModInitializer for Actions {
    fn on_initialize() {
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
