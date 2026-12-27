//! Exercise static data events with resources private to the test mod. Other
//! tables, including the usual game and mod packs, must retain their behavior.
use fabric::{
    data::{AdvancementSource, LootTableSource},
    event::{AdvancementEvents, LootTableEvents},
};

const TRIAL: &str = "rustfabric_lifecycle:callback_probe";

pub(super) fn register() {
    AdvancementEvents::REPLACE.register(|id, original, _, _| {
        if id.to_string()? != TRIAL {
            return Ok(None);
        }
        // Each copy must be independent, even within the same callback.
        let copy = original.to_builder()?;
        let isolated = original.to_builder()?;
        isolated.remove_criterion("keep")?;
        let holder = copy.remove_criterion("drop")?.build(id)?;
        assert_eq!(holder.id()?.to_string()?, TRIAL);
        Ok(Some(holder.value()?))
    });
    AdvancementEvents::REPLACE.register(|id, _, _, _| {
        assert_ne!(id.to_string()?, TRIAL, "a replacement must end the chain");
        Ok(None)
    });
    AdvancementEvents::MODIFY.register(|id, builder, source, _| {
        if id.to_string()? == TRIAL {
            assert_eq!(source, AdvancementSource::Replaced);
            builder.sends_telemetry_event()?;
        }
        Ok(())
    });
    LootTableEvents::REPLACE.register(|key, original, _, _| {
        let id = key.identifier()?;
        if id.to_string()? != TRIAL {
            return Ok(None);
        }
        let copy = original.to_builder()?;
        Ok(Some(copy.set_random_sequence(&id)?.build()?))
    });
    LootTableEvents::REPLACE.register(|key, _, _, _| {
        assert_ne!(
            key.identifier()?.to_string()?,
            TRIAL,
            "a replacement must end the chain"
        );
        Ok(None)
    });
    LootTableEvents::MODIFY.register(|key, _, source, _| {
        if key.identifier()?.to_string()? == TRIAL {
            assert_eq!(source, LootTableSource::Replaced);
        }
        Ok(())
    });
    LootTableEvents::MODIFY_DROPS.register(|table, _, drops| {
        if table.registered_name()? != TRIAL {
            return Ok(());
        }
        assert_eq!(drops.size()?, 1);
        assert_eq!(drops.get(0)?.count()?, 5);
        let original = drops.remove(0)?;
        assert!(drops.is_empty()?);
        let piece = original.split(2)?;
        assert!(drops.add(&piece)?);
        drops.clear()?;
        assert!(drops.add(&original)?);
        assert!(drops.add(&piece)?);
        Ok(())
    });
    LootTableEvents::MODIFY_DROPS.register(|table, _, drops| {
        if table.registered_name()? == TRIAL {
            assert_eq!(drops.size()?, 2);
            assert_eq!(drops.get(0)?.count()?, 3);
            assert_eq!(drops.get(1)?.count()?, 2);
            drops.get(1)?.grow(1)?;
        }
        Ok(())
    });
}
