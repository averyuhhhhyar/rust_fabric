//! One RenderProbe counter pair spans both names of the same Fabric event.
use fabric::client::{
    Tooltip,
    event::{
        BuiltInBlockModelsCallback, ClientTooltipComponentCallback, LevelExtractionEvents,
        LevelRenderEvents, LivingEntityFeatureRenderEvents,
    },
};
use std::sync::atomic::{AtomicI32, Ordering};

static EXTRACTIONS: AtomicI32 = AtomicI32::new(0);
static PREPARATIONS: AtomicI32 = AtomicI32::new(0);
#[fabric::java_export(class = "dev.tests.RenderProbe", abi = "panama")]
fn extractions() -> i32 {
    EXTRACTIONS.load(Ordering::Acquire)
}

#[fabric::java_export(class = "dev.tests.RenderProbe", abi = "panama")]
fn preparations() -> i32 {
    PREPARATIONS.load(Ordering::Acquire)
}

static MODEL_STAGES: AtomicI32 = AtomicI32::new(0);

#[fabric::java_export(class = "dev.tests.RenderProbe", abi = "panama")]
fn model_stages() -> i32 {
    MODEL_STAGES.swap(0, Ordering::AcqRel)
}

fn models() {
    use fabric::client::{
        event::ModelLoadingPlugin as Models,
        model::{Geometry, Occlusion, OutsideClientInit},
    };

    Models::MODIFY_MODEL_ON_LOAD
        .register(|id, prior| {
            if id == "minecraft:block/stone" {
                assert_eq!(
                    Models::MODIFY_MODEL_ON_LOAD.register(|_, v| Ok(v)),
                    Err(OutsideClientInit)
                );
                MODEL_STAGES.fetch_or(1, Ordering::Release);
                return Ok(Occlusion::Disabled);
            }
            Ok(prior)
        })
        .unwrap();
    for (i, (stage, target)) in [
        (
            Models::MODIFY_BLOCK_MODEL_ON_LOAD,
            "minecraft:green_concrete",
        ),
        (
            Models::MODIFY_BLOCK_MODEL_BEFORE_BAKE,
            "minecraft:yellow_concrete",
        ),
        (
            Models::MODIFY_BLOCK_MODEL_AFTER_BAKE,
            "minecraft:red_concrete",
        ),
        (Models::MODIFY_ITEM_MODEL_ON_LOAD, "minecraft:wooden_shovel"),
        (
            Models::MODIFY_ITEM_MODEL_BEFORE_BAKE,
            "minecraft:stone_shovel",
        ),
        (
            Models::MODIFY_ITEM_MODEL_AFTER_BAKE,
            "minecraft:golden_shovel",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        stage
            .register(move |id, prior| {
                Ok(if id == target {
                    Geometry::Hidden
                } else {
                    prior
                })
            })
            .unwrap();
        stage
            .register(move |id, prior| {
                if id == target {
                    assert_eq!(prior, Geometry::Hidden);
                    MODEL_STAGES.fetch_or(2 << i, Ordering::Release);
                }
                Ok(prior)
            })
            .unwrap();
    }
}

pub(super) fn install() {
    models();
    LevelRenderEvents::END_EXTRACTION.register(|context| {
        let _time = context.level_state()?.game_time()?;
        assert_eq!(EXTRACTIONS.fetch_add(1, Ordering::AcqRel) & 1, 0);
        Ok(())
    });
    LevelExtractionEvents::END_EXTRACTION.register(|context| {
        let _camera = context.camera()?.position()?;
        assert_eq!(EXTRACTIONS.fetch_add(1, Ordering::AcqRel) & 1, 1);
        Ok(())
    });
    BuiltInBlockModelsCallback::EVENT.register(|builder| {
        assert!(matches!(
            builder.with_java(|_, _| Ok(())),
            Err(fabric::FabricError::SecurityViolation)
        ));
        PREPARATIONS.fetch_add(1, Ordering::Release);
        Ok(())
    });
    ClientTooltipComponentCallback::EVENT.register(|_| Ok(None));
    ClientTooltipComponentCallback::EVENT
        .register(|_| Ok(Some(Tooltip::Text("rf-tooltip".into()))));
    ClientTooltipComponentCallback::EVENT.register(|_| panic!("first tooltip already decided"));
    LivingEntityFeatureRenderEvents::ALLOW_CAPE_RENDER.register(|state| Ok(!state.is_spectator()?));
    LivingEntityFeatureRenderEvents::ALLOW_CAPE_RENDER.register(|state| {
        assert!(!state.is_spectator()?);
        state.show_cape()
    });
}
