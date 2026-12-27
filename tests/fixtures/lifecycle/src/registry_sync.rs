//! Record only IDs for the tests. No registry object leaves the callback.
use fabric::content::registry_sync::{
    Registries, RegistryEntryAddedCallback, RegistryIdRemapCallback,
};
use std::sync::atomic::{AtomicI32, Ordering};

static OBSERVED: [AtomicI32; 8] = [const { AtomicI32::new(-1) }; 8];

#[fabric::java_export(class = "dev.tests.RegistryProbe", abi = "panama")]
fn read(index: i32) -> i32 {
    OBSERVED[index as usize].load(Ordering::Acquire)
}

const GEM: &str = "rustfabric_lifecycle:gem";

pub fn register() {
    macro_rules! observe {
        ($registry:ident, $slot:literal, $id:expr) => {
            RegistryEntryAddedCallback::event(Registries::$registry)
                .register(|_, event| {
                    assert!(!event.object.is_null());
                    if event.key.as_str() == $id {
                        OBSERVED[$slot].store(event.raw_id, Ordering::Release);
                    }
                    Ok(())
                })
                .unwrap();
        };
    }
    observe!(ITEM, 0, GEM);
    observe!(BLOCK, 1, "rustfabric_lifecycle:beacon_brick");
    observe!(FLUID, 2, "rustfabric_lifecycle:nectar");
    observe!(ENTITY_TYPE, 3, "rustfabric_lifecycle:glider");
    RegistryEntryAddedCallback::event(Registries::ITEM)
        .register(|_, event| {
            if event.key.as_str() == GEM {
                assert_eq!(read(0), event.raw_id);
                OBSERVED[4].store(event.raw_id, Ordering::Release);
            }
            if event.key.as_str() == "minecraft:stone" {
                OBSERVED[5].store(event.raw_id, Ordering::Release);
            }
            Ok(())
        })
        .unwrap();
    RegistryIdRemapCallback::event(Registries::ITEM)
        .register(|java, state| {
            // Test the public Fabric invoker's identity map. Real remote IDs
            // need not equal the original slot; compare names, not numbers.
            if let Some((old, new)) = state.raw_id_changes().find(|&(old, _)| old == read(0))
                && state.id_from_old(java, old)?.as_deref() == Some(GEM)
                && state.id_from_new(java, new)?.as_deref() == Some(GEM)
            {
                OBSERVED[6].store(new, Ordering::Release);
            }
            OBSERVED[7].fetch_add(1, Ordering::AcqRel);
            Ok(())
        })
        .unwrap();
    if false {
        RegistryIdRemapCallback::event(Registries::FLUID)
            .register(|_, _| Ok(()))
            .unwrap();
    }
}
