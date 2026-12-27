//! Register the whole catalog on the physical client and the shared subset on
//! the dedicated server. Report actual invocations separately from registration.
use fabric::prelude::*;

macro_rules! observe {
    ($event:path, |$($arg:pat_param),*| $reply:expr, $name:literal) => {{
        // Permissions and storage providers may run on concurrent callers.
        let seen = std::sync::Once::new();
        $event.register(move |$($arg),*| {
            seen.call_once(|| println!("RUST_FABRIC_OBSERVED {}", $name));
            Ok($reply)
        });
    }};
}

include!(concat!(env!("OUT_DIR"), "/subscriptions.rs"));

#[fabric::init(id = "all-events")]
pub struct AllEvents;

impl ModInitializer for AllEvents {
    fn on_initialize() {
        common();
    }
}

impl ClientModInitializer for AllEvents {
    fn on_initialize_client() {
        client();
    }
}
