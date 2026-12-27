//! One mod, compiled under different feature sets for packaging regression tests.
use fabric::prelude::*;

#[fabric::init(id = "usage")]
pub struct Usage;

#[cfg(feature = "play")]
impl ModInitializer for Usage {
    fn on_initialize() {
        use fabric::server::play::PlayChannel;
        static ECHO: PlayChannel = PlayChannel::new("usage:echo", 256, 256);
        static SKIPPED: PlayChannel =
            PlayChannel::new("usage:skip", 256, 256).unless_mod_loaded("fabricloader");
        static LAST: PlayChannel =
            PlayChannel::new("usage:last", 256, 256).unless_mod_loaded("absent_owner");
        ECHO.register(|ctx, peer, bytes| {
            assert!(ECHO.is_registered() && !SKIPPED.is_registered() && LAST.is_registered());
            assert_eq!(ECHO.connection(ctx)?, Some(peer));
            assert_eq!(SKIPPED.connection(ctx)?, None);
            assert!(!SKIPPED.send(ctx, peer, bytes)?);
            assert!(!SKIPPED.send_unannounced(ctx, peer, bytes)?);
            assert!(ECHO.send(ctx, peer, bytes)?);
            Ok(())
        })
        .unwrap();
        SKIPPED
            .register(|_, _, _| panic!("skipped channel received a payload"))
            .unwrap();
        LAST.register(|ctx, peer, bytes| {
            assert!(LAST.send(ctx, peer, bytes)?);
            Ok(())
        })
        .unwrap();
    }
}

impl ClientModInitializer for Usage {
    fn on_initialize_client() {
        #[cfg(feature = "lifecycle")]
        {
            use fabric::client::event::{ClientLifecycleEvents, ClientPlayConnectionEvents};
            ClientLifecycleEvents::CLIENT_STOPPING.register_local(|_| Ok(()));
            ClientPlayConnectionEvents::JOIN.register_local(|_, _, _| Ok(()));
            ClientPlayConnectionEvents::DISCONNECT.register_local(|_, _| Ok(()));
        }
        #[cfg(feature = "reflection")]
        fabric::retain_all();
        #[cfg(any(
            feature = "tick",
            all(feature = "target-specific", target_os = "windows")
        ))]
        {
            use fabric::client::event::ClientTickEvents;
            let mut tick = 0;
            ClientTickEvents::END_CLIENT_TICK.register(move |client| {
                let _ = client;
                tick += 1;
                if tick == 1 {
                    assert!(fabric::minecraft::cached_items().is_none());
                    assert!(fabric::minecraft::cached_blocks().is_none());
                }
                #[cfg(feature = "items")]
                usage_helper::check_items(client, "demo:custom")?;
                #[cfg(feature = "blocks")]
                usage_helper::check_blocks!(client);
                #[cfg(feature = "indirect")]
                {
                    let check: &dyn usage_helper::Check =
                        std::hint::black_box(&usage_helper::ServerCheck);
                    check.inspect(client)?;
                }
                #[cfg(any(
                    feature = "display",
                    feature = "identity",
                    feature = "details",
                    feature = "whole"
                ))]
                let inventory = client.player()?.expect("fixture player").inventory()?;
                #[cfg(feature = "display")]
                {
                    let slots = inventory.snapshot()?;
                    assert!(slots[0].is_empty());
                    assert_eq!(slots[1].count(), 3);
                    assert_eq!(slots[1].name(), "Pick ⛏ 🟨");
                }
                #[cfg(feature = "identity")]
                {
                    let stack = inventory.stack(1)?.snapshot()?;
                    let items = fabric::minecraft::cached_items().expect("snapshot IDs");
                    assert_eq!(items.key(stack.item().expect("nonempty")), "demo:custom");
                }
                #[cfg(feature = "details")]
                {
                    let stack = inventory.stack(1)?.snapshot()?;
                    assert_eq!((stack.damage(), stack.max_damage()), (2, 10));
                    assert!(!stack.is_stackable());
                }
                #[cfg(feature = "whole")]
                {
                    let slots = inventory.snapshot()?;
                    assert_eq!(slots[1], inventory.stack(1)?.snapshot()?);
                    assert!(format!("{:?}", slots[1]).contains("Pick ⛏ 🟨"));
                }
                assert_eq!(
                    fabric::minecraft::cached_items().is_some(),
                    cfg!(any(
                        feature = "items",
                        feature = "identity",
                        feature = "whole"
                    ))
                );
                assert_eq!(
                    fabric::minecraft::cached_blocks().is_some(),
                    cfg!(feature = "blocks")
                );
                println!("usage:tick {tick}");
                Ok(())
            });
        }
    }
}
