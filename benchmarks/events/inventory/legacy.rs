//! Print the inventory once when the survival inventory screen opens.
#![deny(unsafe_code)]

use fabric::client::event::ClientTickEvents;
use fabric::minecraft::client::gui::InventoryScreen;
use fabric::prelude::*;

#[fabric::init(artifact = "hello-world-baseline")]
pub struct HelloWorld;

impl ClientModInitializer for HelloWorld {
    fn on_initialize_client() {
        let mut was_open = false;
        ClientTickEvents::END_CLIENT_TICK.register(move |client| {
            let is_open = match client.screen()? {
                Some(screen) => screen.is::<InventoryScreen>()?,
                None => false,
            };
            let opened = is_open && !was_open;
            was_open = is_open;
            if opened && let Some(player) = client.player()? {
                let inventory = player.inventory()?.snapshot()?;
                println!("Player inventory:");
                for (index, stack) in inventory.iter().enumerate() {
                    if !stack.is_empty() {
                        println!("Slot {index}: {} x{}", stack.name(), stack.count());
                    }
                }
            }
            Ok(())
        });
    }
}
