//! Probe Fabric's default builder and Minecraft's live modifier lifetimes.
use fabric::{
    content::mob::{MobKey, Modifier, Operation},
    event::{EntitySleepEvents, FabricDefaultAttributeRegistry, ServerPlayerEvents},
};
const LUCK: &str = "minecraft:luck";
const GLIDER: &str = "rustfabric_lifecycle:glider";
const BONUS: Modifier = Modifier::new("rustfabric_lifecycle:visitor", 2.0, Operation::AddValue);

pub fn register() {
    FabricDefaultAttributeRegistry::MODIFY.register_local(|context| {
        let mob = MobKey::parse(GLIDER).unwrap();
        assert!(!mob.set_base(context, "minecraft:absent", 5.0)?);
        assert!(!mob.set_base(context, LUCK, f64::NAN)?);
        // Both keys exist but an item entity has no living supplier.
        assert!(
            !MobKey::parse("minecraft:item")
                .unwrap()
                .set_base(context, LUCK, 3.0)?
        );
        assert!(mob.set_base(context, LUCK, 1.5)?);
        Ok(())
    });
    FabricDefaultAttributeRegistry::MODIFY.register_local(|context| {
        assert!(
            MobKey::parse(GLIDER)
                .unwrap()
                .set_base(context, LUCK, 2.5)?
        );
        Ok(())
    });

    // A real player joins again with a new actor after the save reopens.
    ServerPlayerEvents::JOIN.register_local(|actor| {
        assert!(BONUS.apply_transient(actor, LUCK)?);
        assert!(!BONUS.apply_transient(actor, LUCK)?);
        assert!(BONUS.remove_transient(actor, LUCK)?);
        assert!(!BONUS.remove_transient(actor, LUCK)?);
        Ok(())
    });
    ServerPlayerEvents::COPY_FROM.register_local(|old, _, _| {
        assert!(!BONUS.apply_transient(old, LUCK)?);
        Ok(())
    });

    // The dedicated test invokes this listener with an out-of-world Y.
    EntitySleepEvents::START_SLEEPING.register_local(|actor, pos| {
        if pos.y()? != -8192 {
            return Ok(());
        }
        match pos.x()? {
            1 => {
                assert!(BONUS.apply_transient(actor, LUCK)?);
                assert!(!BONUS.apply_transient(actor, LUCK)?);
                let wrong = Modifier::new("rustfabric_lifecycle:visitor", 9.0, Operation::AddValue);
                assert!(!wrong.remove_transient(actor, LUCK)?);
                let foreign = Modifier::new("minecraft:other", 2.0, Operation::AddValue);
                assert!(!foreign.apply_transient(actor, LUCK)?);
            }
            2 => assert!(BONUS.remove_transient(actor, LUCK)?),
            3 => {
                assert!(!BONUS.remove_transient(actor, LUCK)?);
                assert!(!BONUS.apply_transient(actor, LUCK)?);
            }
            4 => {
                let intrinsic =
                    Modifier::new("rustfabric_lifecycle:guard", 6.0, Operation::AddValue);
                assert!(!intrinsic.remove_transient(actor, "minecraft:max_health")?);
                assert!(!intrinsic.apply_transient(actor, "minecraft:max_health")?);
            }
            5 => assert!(!BONUS.apply_transient(actor, LUCK)?),
            _ => panic!("unexpected attribute probe"),
        }
        Ok(())
    });
}
