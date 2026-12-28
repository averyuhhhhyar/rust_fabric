//! Exercise scoped PLAY replies with two in-memory server connections.
mod mirror;
mod negotiation;
use fabric::{
    ModInitializer,
    java::{JObject, Java},
    server::play::{PlayChannel, PlayConnection},
};
use std::sync::Mutex;

// Deliberately retain a single token to probe wrong-player and stale sends.
static SAVED: Mutex<Option<PlayConnection>> = Mutex::new(None);
static OWNED: PlayChannel =
    PlayChannel::new("playtest:owned", 1, 1).unless_mod_loaded("rustfabric-play-test");
static PEER: PlayChannel =
    PlayChannel::new("playtest:peer", 257, 257).unless_mod_loaded("playtest-absent");

// A Java export may reply only to the exact peer that opened the channel.
#[fabric::java_export(class = "dev.rustfabric.play.PeerReplies")]
fn reply<'a>(java: &mut Java<'_, 'a>, player: JObject<'a>) -> fabric::Result<bool> {
    let peer = *SAVED.lock().unwrap();
    let Some(peer) = peer else {
        return Ok(false);
    };
    Ok(
        fabric::server::commands::with_java_player(java, &player, |ctx| {
            PEER.send_unannounced(ctx, peer, b"reply")
        })?
        .unwrap_or(false),
    )
}

#[fabric::init(id = "playtest")]
pub struct PlayTest;

impl ModInitializer for PlayTest {
    fn on_initialize() {
        if negotiation::common() {
            return;
        }
        OWNED
            .register(|_, _, _| panic!("foreign channel reached Rust"))
            .unwrap();
        mirror::common();
        PEER.register(|ctx, peer, bytes| {
            assert!(!OWNED.is_registered());
            assert_eq!(OWNED.connection(ctx)?, None);
            assert!(!OWNED.send(ctx, peer, bytes)?);
            assert!(!OWNED.send_unannounced(ctx, peer, bytes)?);
            assert!(PEER.is_registered());
            assert_eq!(PEER.connection(ctx)?, Some(peer));
            assert!(!PEER.send(ctx, peer, bytes)?);
            assert!(PEER.send_unannounced(ctx, peer, &[0; 258]).is_err());

            let (saved, first) = {
                let mut saved = SAVED.lock().unwrap();
                let first = saved.is_none();
                if bytes == b"open" {
                    *saved = Some(peer);
                }
                (saved.expect("send open first"), first)
            };
            if first {
                fabric::event::UseItemCallback::EVENT
                    .server_side()
                    .main_hand()
                    .register_local(|_, _, _| Ok(fabric::minecraft::InteractionResult::Consume));
            }
            let sent = PEER.send_unannounced(ctx, saved, bytes)?;
            assert_eq!(sent, saved == peer);
            if !sent {
                assert!(PEER.send_unannounced(ctx, peer, b"stale")?);
            }
            Ok(())
        })
        .unwrap();
    }
}
