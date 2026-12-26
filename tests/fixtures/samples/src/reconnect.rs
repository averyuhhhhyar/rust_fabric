//! Two integrated-server sessions in one real client. An unscoped observer
//! spans both sessions. A connection-specific worker and its waiting input
//! must be dropped at each disconnect, before the next player exists.
use super::{ClientTickEvents, Player, add};

struct Running(usize);

impl Drop for Running {
    fn drop(&mut self) {
        add(self.0 + 1, 1);
    }
}

async fn watch(slot: usize, health: f32) {
    assert!(health.is_finite());
    let _running = Running(slot);
    add(slot, 1);
    std::future::pending::<()>().await;
}

pub(super) fn install() {
    let health = ClientTickEvents::END_CLIENT_TICK
        .require_player()
        .snapshot(Player::health());
    health
        .ordered()
        .queue::<1>()
        .cancel_on_disconnect()
        .register_async(|value| watch(0, value))
        .unwrap();
    health
        .skip_if_busy()
        .register_async(|value| watch(2, value))
        .unwrap();
}
