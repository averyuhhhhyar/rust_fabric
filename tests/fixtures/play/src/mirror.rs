//! Two round trips, with the client reopening its save in between.
use crate::{OWNED, PlayTest};
use fabric::{
    ClientModInitializer,
    client::{
        event::ClientTickEvents,
        play::{ClientPeer, PlayChannel},
    },
    server::play::RegistrationError,
};
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

static MIRROR: PlayChannel = PlayChannel::new("playtest:mirror", 4, 257);
static DOWN: PlayChannel = PlayChannel::new("playtest:down", 1, 256);
static LAST: Mutex<Option<ClientPeer>> = Mutex::new(None);
static REPLIES: AtomicUsize = AtomicUsize::new(0);
static STARTS: AtomicUsize = AtomicUsize::new(0);
static DELIVERIES: AtomicUsize = AtomicUsize::new(0);
const OPEN: &[u8] = &[0, 255, 3, 4];
// Exercise both receive paths on every client connection, including reopen.
fn acceptance() -> [u8; 257] {
    std::array::from_fn(|i| i as u8)
}

#[fabric::java_export(class = "dev.rustfabric.play.ClientReceipt", abi = "panama")]
fn completed() -> i32 {
    let delivered = DELIVERIES.load(Ordering::Acquire);
    if STARTS.load(Ordering::Acquire) > 0 && REPLIES.load(Ordering::Acquire) == delivered {
        delivered as i32
    } else {
        0
    }
}

pub(super) fn common() {
    DOWN.register_codecs().unwrap();
    assert!(matches!(
        DOWN.register(|_, _, _| Ok(())),
        Err(RegistrationError::Duplicate)
    ));
    MIRROR
        .register(|ctx, peer, bytes| {
            if bytes == OPEN {
                assert!(MIRROR.send(ctx, peer, &acceptance())?);
            } else {
                assert_eq!(bytes, b"done");
                assert!(DOWN.send(ctx, peer, &acceptance()[..256])?);
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(
        MIRROR.register_client(|_, _| Ok(())),
        Err(RegistrationError::Late)
    );
}

impl ClientModInitializer for PlayTest {
    fn on_initialize_client() {
        if crate::negotiation::client() {
            return;
        }
        assert!(
            !OWNED
                .register_client(|_, _| panic!("skipped channel"))
                .unwrap()
        );
        assert!(
            DOWN.register_client(|_, bytes| {
                assert_eq!(bytes, &acceptance()[..256]);
                DELIVERIES.fetch_add(1, Ordering::Release);
                Ok(())
            })
            .unwrap()
        );
        assert!(
            MIRROR
                .register_client(|reply, bytes| {
                    assert_eq!(bytes, acceptance());
                    assert_eq!(Some(reply.peer()), *LAST.lock().unwrap());
                    assert!(reply.send(&[0; 5]).is_err());
                    if REPLIES.fetch_add(1, Ordering::AcqRel) == 0 {
                        ClientTickEvents::START_CLIENT_TICK.register_local(|_| {
                            STARTS.fetch_add(1, Ordering::Release);
                            Ok(())
                        });
                    }
                    assert!(reply.send(b"done")?);
                    Ok(())
                })
                .unwrap()
        );
        assert_eq!(
            MIRROR.register_client(|_, _| Ok(())),
            Err(RegistrationError::Duplicate)
        );
        ClientTickEvents::END_CLIENT_TICK.register_local(|client| {
            let Some(peer) = MIRROR.client_connection(client)? else {
                return Ok(());
            };
            let previous = {
                let mut last = LAST.lock().unwrap();
                if *last == Some(peer) {
                    return Ok(());
                }
                last.replace(peer)
            };
            assert!(OWNED.client_connection(client)?.is_none());
            assert!(DOWN.client_connection(client)?.is_none());
            assert_eq!(
                MIRROR.register_client(|_, _| Ok(())),
                Err(RegistrationError::Late)
            );
            if let Some(stale) = previous {
                assert!(!MIRROR.send_to_server(client, stale, b"old")?);
            }
            assert!(MIRROR.send_to_server(client, peer, &[0; 5]).is_err());
            assert!(MIRROR.send_to_server(client, peer, OPEN)?);
            Ok(())
        });
    }
}
