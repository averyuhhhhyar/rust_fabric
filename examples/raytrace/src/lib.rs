//! Vulkan-only hybrid lighting for the Minecraft world and an optional
//! independent, analytically verifiable demonstration scene.
use engine::Engine;
use fabric::{client::vulkan, prelude::*};

mod acceleration;
mod buffer;
mod engine;
mod gpu;
mod history;
mod mesh;
mod options;
mod pipeline;
mod render;
mod settings;
mod terrain;
#[cfg(feature = "validation")]
mod timing;
#[cfg(feature = "validation")]
mod validation;

#[fabric::init(id = "rust-raytrace", group = "dev.rustfabric.examples")]
pub struct Raytrace;

impl ClientModInitializer for Raytrace {
    fn on_initialize_client() {
        options::install();
        terrain::install();
        engine::install();
        vulkan::register_prepare(Engine::startup);
        vulkan::register_world(Engine::world);
        vulkan::register_ray_query(Engine::preview);
    }
}
