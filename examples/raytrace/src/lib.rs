//! An original raytraced inset over the live world. The HUD renders after us.
use fabric::{client::vulkan, prelude::*};

mod acceleration;
mod buffer;
mod gpu;
mod mesh;
mod settings;
#[cfg(feature = "validation")]
mod validation;

#[fabric::init(id = "rust-raytrace", group = "dev.rustfabric.examples")]
pub struct Raytrace;

impl ClientModInitializer for Raytrace {
    fn on_initialize_client() {
        assert!(vulkan::with_frame(|_| ()).is_none());
        #[cfg(feature = "validation")]
        {
            vulkan::register_prepare(|frame| {
                println!(
                    "RUST_RAYTRACE_PREPARE ray_query={}",
                    frame.ray_query().is_some()
                );
                true
            });
            vulkan::register_world(|frame, world| {
                static FIRST: std::sync::Once = std::sync::Once::new();
                FIRST.call_once(|| {
                    assert!(world.clip_to_world.iter().all(|v| v.is_finite()));
                    println!(
                        "RUST_RAYTRACE_WORLD {:?} {:?} {:?} {:?} {:?}",
                        frame.format,
                        frame.extent,
                        world.depth_format,
                        world.eye,
                        world.clip_to_world
                    );
                });
            });
        }
        vulkan::register_ray_query(|frame| {
            frame
                .with_resource(
                    || gpu::Scene::create(frame),
                    |scene| scene.as_mut().map_or(Ok(()), |gpu| gpu.draw(frame)),
                )
                .expect("record raytrace inset");
        });
    }
}
