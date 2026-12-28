//! Synchronous PLAY packets delivered to the game client.
use super::{ACTIVE, PlayChannel, RegistrationError, invalid};
use crate::{Result, minecraft::client::Minecraft};
use jni::{
    Env, JValue, jni_sig, jni_str,
    objects::{Auto, JByteArray, JClass, JObject},
};
use std::{cell::RefCell, sync::OnceLock};

/// The current server connection. Tokens become invalid on disconnect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientPeer(i64);

/// Delivers one complete payload on the client thread. Retain only owned
/// data and check the connection again before publishing a delayed reply.
pub type ClientReceiver = fn(&mut ClientReply<'_, '_>, &[u8]) -> Result<()>;

/// Reply to the exact connection and channel that delivered this message.
pub struct ClientReply<'a, 'local> {
    env: &'a mut Env<'local>,
    bridge: &'a JClass<'local>,
    client: &'a JObject<'local>,
    channel: &'a PlayChannel,
    peer: ClientPeer,
}
impl ClientReply<'_, '_> {
    pub fn peer(&self) -> ClientPeer {
        self.peer
    }

    /// False if the channel was not announced or the connection changed.
    pub fn send(&mut self, bytes: &[u8]) -> Result<bool> {
        self.channel.with_slot(false, |slot| {
            if bytes.len() > self.channel.incoming {
                return Err(invalid());
            }
            let payload = Auto::new(self.env.byte_array_from_slice(bytes)?);
            self.env
                .call_static_method(
                    self.bridge,
                    jni_str!("sendClientPlay"),
                    jni_sig!("(Ljava/lang/Object;IJ[B)Z"),
                    &[
                        JValue::Object(self.client),
                        JValue::Int(slot),
                        JValue::Long(self.peer.0),
                        JValue::Object(&payload),
                    ],
                )?
                .z()
        })
    }
}

type Table = Vec<Option<ClientReceiver>>;
thread_local! {
    static SETUP:RefCell<Option<Table>>=const{RefCell::new(None)};
}
static READY: OnceLock<Table> = OnceLock::new();
static ATTEMPTED: OnceLock<()> = OnceLock::new();
static INSTALLED: OnceLock<()> = OnceLock::new();

pub(crate) fn initialize(run: impl FnOnce() -> i32) -> i32 {
    if READY.get().is_some() || SETUP.with_borrow(Option::is_some) {
        return -2;
    }
    let Some(active) = ACTIVE.get() else {
        return -2;
    };
    SETUP.set(Some(vec![None; active.len()]));
    let result = fabric_runtime::contain_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or(-2);
    let Some(table) = SETUP.take() else { return -2 };
    if result >= 0 && READY.set(table).is_err() {
        return -2;
    }
    result
}

fn reserve(
    table: &mut Option<Table>,
    slot: Option<i32>,
    receive: ClientReceiver,
) -> std::result::Result<bool, RegistrationError> {
    let rows = table.as_mut().ok_or(RegistrationError::Late)?;
    let Some(slot) = slot else { return Ok(false) };
    let row = rows.get_mut(slot as usize).ok_or(RegistrationError::Late)?;
    if row.is_some() {
        return Err(RegistrationError::Duplicate);
    }
    *row = Some(receive);
    Ok(true)
}

impl PlayChannel {
    /// Install the shared codecs from the common initializer without
    /// subscribing a server receiver. For a two-way mod call [Self::register]
    /// instead. Both routes permit [Self::register_client].
    pub fn register_codecs(&'static self) -> std::result::Result<(), RegistrationError> {
        if !fabric_bindings::CLIENT_PLAY {
            let _: Result<()> = fabric_bindings::omitted("__rustfabric_use_v2[client.play]__");
        }
        self.stage(None)
    }

    /// Install a receiver during the client initializer. Use the same static
    /// channel as in the common initializer. Returns false for skipped or
    /// unregistered channels. A second receiver is an error.
    pub fn register_client(
        &'static self,
        receive: ClientReceiver,
    ) -> std::result::Result<bool, RegistrationError> {
        if !fabric_bindings::CLIENT_PLAY {
            let _: Result<()> = fabric_bindings::omitted("__rustfabric_use_v2[client.play]__");
        }
        SETUP.with_borrow_mut(|setup| reserve(setup, self.active_slot(), receive))
    }

    /// Current connection, only if the server announced this channel.
    pub fn client_connection(&self, client: &Minecraft<'_, '_>) -> Result<Option<ClientPeer>> {
        if !fabric_bindings::CLIENT_PLAY {
            return fabric_bindings::omitted("__rustfabric_use_v2[client.play]__");
        }
        self.with_slot(None, |slot| {
            client.with_java(|java, object| {
                let token = java
                    .env
                    .call_static_method(
                        java.bridge,
                        jni_str!("clientPlayConnection"),
                        jni_sig!("(Ljava/lang/Object;I)J"),
                        &[JValue::Object(object.as_ref()), JValue::Int(slot)],
                    )?
                    .j()?;
                Ok((token > 0).then_some(ClientPeer(token)))
            })
        })
    }

    /// Send to a supporting server only while the same connection is live.
    pub fn send_to_server(
        &self,
        client: &Minecraft<'_, '_>,
        peer: ClientPeer,
        bytes: &[u8],
    ) -> Result<bool> {
        if !fabric_bindings::CLIENT_PLAY {
            return fabric_bindings::omitted("__rustfabric_use_v2[client.play]__");
        }
        if self.active_slot().is_none() {
            return Ok(false);
        }
        client.with_java(|java, object| {
            ClientReply {
                env: java.env,
                bridge: java.bridge,
                client: object.as_ref(),
                channel: self,
                peer,
            }
            .send(bytes)
        })
    }
}

// -1 installs common codecs, -2 installs client receivers. Other
// negative values encode -3 - slot. Reject MIN before negation.
fn decode(slot: i32) -> Option<usize> {
    usize::try_from(slot.checked_neg()?.checked_sub(3)?).ok()
}

pub(super) fn dispatch<'local>(
    env: &mut Env<'local>,
    class: JClass<'local>,
    client: JObject<'local>,
    slot: i32,
    token: i64,
    data: JByteArray<'local>,
) -> Result<()> {
    let table = READY.get().ok_or_else(invalid)?;
    if slot == -2 && client.is_null() && token == 0 && data.is_null() {
        ATTEMPTED.set(()).map_err(|_| invalid())?;
        for (index, entry) in table.iter().enumerate() {
            if entry.is_some() {
                env.call_static_method(
                    &class,
                    jni_str!("registerClientPlay"),
                    jni_sig!("(I)V"),
                    &[JValue::Int(index as i32)],
                )?
                .v()?;
            }
        }
        return INSTALLED.set(()).map_err(|_| invalid());
    }
    INSTALLED.get().ok_or_else(invalid)?;
    let index = decode(slot).ok_or_else(invalid)?;
    let receive = table.get(index).copied().flatten().ok_or_else(invalid)?;
    let (channel, _) = ACTIVE
        .get()
        .and_then(|rows| rows.get(index))
        .ok_or_else(invalid)?;
    if client.is_null() || token <= 0 {
        return Err(invalid());
    }
    super::with_payload(env, &data, channel.outgoing, |env, bytes| {
        let mut ctx = ClientReply {
            env,
            bridge: &class,
            client: &client,
            channel,
            peer: ClientPeer(token),
        };
        receive(&mut ctx, bytes)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_client_slots_never_overlap_bootstrap_or_server() {
        for invalid in [i32::MIN, -2, -1, 0, 1, i32::MAX] {
            assert_eq!(decode(invalid), None);
        }
        for slot in [0, 1, 255, 32767, i32::MAX - 3] {
            assert_eq!(decode(-3 - slot), Some(slot as usize));
        }
    }
    #[test]
    fn a_missing_middle_channel_and_a_duplicate_do_not_replace_slots() {
        let receive: ClientReceiver = |_, _| Ok(());
        let mut pending = Some(vec![None; 2]);
        assert_eq!(reserve(&mut pending, None, receive), Ok(false));
        assert_eq!(reserve(&mut pending, Some(1), receive), Ok(true));
        assert_eq!(
            reserve(&mut pending, Some(1), receive),
            Err(RegistrationError::Duplicate)
        );
        assert_eq!(
            reserve(&mut pending, Some(-1), receive),
            Err(RegistrationError::Late)
        );
        assert!(pending.take().unwrap()[0].is_none());
        assert_eq!(
            reserve(&mut pending, Some(0), receive),
            Err(RegistrationError::Late)
        );
    }
}
