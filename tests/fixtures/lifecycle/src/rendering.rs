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

pub(super) fn install() {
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
