//! The command handler and slot changes cross the actual game rule registry.
use fabric::{
    content::{GameRule, RegistrationError, RuleCategory, RuleUpdate},
    event::{ServerLifecycleEvents, ServerTickEvents},
};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

static UPDATED: AtomicI32 = AtomicI32::new(0);
static SWITCHED: AtomicBool = AtomicBool::new(false);

pub fn register() {
    let budget = "rustfabric_lifecycle:spawn_budget";
    assert_eq!(
        GameRule::integer(11, -4, 10).register(budget),
        Err(RegistrationError::InvalidRuleRange {
            default: 11,
            min: -4,
            max: 10
        })
    );
    let limit = GameRule::integer(3, -4, 10)
        .category(RuleCategory::Spawning)
        .on_change(|new| UPDATED.store(new, Ordering::SeqCst))
        .register(budget)
        .unwrap();
    assert_eq!(
        GameRule::boolean(false).register(budget),
        Err(RegistrationError::Duplicate)
    );
    let enabled = GameRule::boolean(false)
        .on_change(|new| SWITCHED.store(new, Ordering::SeqCst))
        .register("rustfabric_lifecycle:enable_bonus")
        .unwrap();
    let observed = GameRule::integer(0, -4, 10)
        .register("rustfabric_lifecycle:observed_budget")
        .unwrap();

    ServerLifecycleEvents::SERVER_STARTED.register_local(move |server| {
        // The same mod instance can open a different save. Always re-read
        // world settings and discard notification state at this boundary.
        UPDATED.store(0, Ordering::SeqCst);
        SWITCHED.store(false, Ordering::SeqCst);
        let value = limit.get(server)?;
        assert_eq!(limit.get(&server.overworld()?)?, value);
        assert_eq!(
            limit.set(server, 11)?,
            RuleUpdate::OutOfRange {
                value: 11,
                min: -4,
                max: 10
            }
        );
        assert_eq!(limit.get(server)?, value);
        Ok(())
    });

    ServerTickEvents::END_SERVER_TICK.register_local(move |server| {
        if SWITCHED.load(Ordering::SeqCst) && UPDATED.load(Ordering::SeqCst) == -4 {
            let level = server.overworld()?;
            assert!(enabled.get(&level)?);
            assert_eq!(limit.get(&level)?, -4);
            assert_eq!(observed.set(&level, -4)?, RuleUpdate::Applied);
            assert_eq!(observed.get(server)?, -4);
            assert_eq!(limit.set(server, 10)?, RuleUpdate::Applied);
            assert_eq!(UPDATED.load(Ordering::SeqCst), 10);
            assert_eq!(enabled.set(server, false)?, RuleUpdate::Applied);
            assert!(!SWITCHED.load(Ordering::SeqCst));
        }
        Ok(())
    });
}
