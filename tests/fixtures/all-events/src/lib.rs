//! Register the whole catalog on the physical client and the shared subset on
//! the dedicated server. Report actual invocations separately from registration.
use fabric::prelude::*;

macro_rules! observe {
    ($event:path, |$($arg:pat_param),*| $reply:expr, $name:literal) => {{
        let mut seen = false;
        $event.register(move |$($arg),*| {
            if !seen {
                seen = true;
                println!("RUST_FABRIC_OBSERVED {}", $name);
            }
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
