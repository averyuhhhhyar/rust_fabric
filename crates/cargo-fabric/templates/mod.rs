use fabric::prelude::*;

#[fabric::init]
pub struct ExampleMod;

impl ClientModInitializer for ExampleMod {
    fn on_initialize_client() {
        println!("{} loaded", env!("CARGO_PKG_NAME"));
    }
}
