use fabric::{
    client::event::ClientEvent,
    event::{Tick, filter::Screen},
    minecraft::client::gui::InventoryScreen,
};

pub fn inventory<const EVENT: i32>(event: Tick<EVENT, ClientEvent>) {
    event
        .require_player()
        .when(Screen::is::<InventoryScreen>())
        .on_enter()
        .register(|client| {
            assert_eq!(client.player().id()?, 7);
            super::hit(0);
            Ok(())
        });
}
