//! Print the inventory once when the survival inventory screen opens.
#![deny(unsafe_code)]

use fabric::client::event::ClientTickEvents;
use fabric::event::filter::Screen;
use fabric::minecraft::client::gui::InventoryScreen;
use fabric::prelude::*;

#[fabric::init]
pub struct HelloWorld;

impl ClientModInitializer for HelloWorld {
    fn on_initialize_client() {
        ClientTickEvents::END_CLIENT_TICK
            .require_player()
            .when(Screen::is::<InventoryScreen>())
            .on_enter()
            .register(|client| {
                let inventory = client.player().inventory()?.snapshot()?;
                println!("Player inventory:");
                for (index, stack) in inventory.iter().enumerate() {
                    if !stack.is_empty() {
                        println!("Slot {index}: {} x{}", stack.name(), stack.count());
                    }
                }
                Ok(())
            });
    }
}
