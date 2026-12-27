//! Bounded, unframed PLAY payloads on the server thread.
//!
//! Register from the common initializer, before any player connects.
//! The callback receives the player's own command source. Authenticate
//! requests and check permissions before changing game state.
//!
//! ```no_run
//! use fabric::server::play::{PlayChannel, RegistrationError};
//! static ECHO: PlayChannel = PlayChannel::new("example:echo", 256, 256);
//! fn register() -> Result<(), RegistrationError> {
//!     ECHO.register(|ctx, peer, data| {
//!         ECHO.send(ctx, peer, data)?;
//!         Ok(())
//!     })
//! }
//! ```
use super::commands::{Context, invalid, valid_node};
use crate::Result;
use jni::{
    Env, JValue, jni_sig, jni_str,
    objects::{Auto, JByteArray, JClass, JObject},
};
use std::{
    fmt,
    sync::{Mutex, OnceLock},
};

/// Equality token for a live PLAY session in this mod. A reconnect invalidates it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlayConnection(i64);

/// The bytes are valid for this callback. Retain only owned, validated data.
pub type Receiver = fn(&mut Context<'_, '_>, PlayConnection, &[u8]) -> Result<()>;

/// One bidirectional PLAY channel. Define as a static and register once.
pub struct PlayChannel {
    name: &'static str,
    incoming: usize,
    outgoing: usize,
    slot: OnceLock<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationError {
    InvalidName,
    InvalidLimits,
    Duplicate,
    Late,
    TooMany,
}

impl fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidName => "invalid or reserved PLAY channel identifier",
            Self::InvalidLimits => "invalid PLAY payload size limits",
            Self::Duplicate => "PLAY channel is already registered",
            Self::Late => "register PLAY channels during common initialization",
            Self::TooMany => "too many registered PLAY channels",
        })
    }
}

impl std::error::Error for RegistrationError {}

type Entry = (&'static PlayChannel, Receiver);
static STAGING: Mutex<Option<Vec<Entry>>> = Mutex::new(Some(Vec::new()));
static ACTIVE: OnceLock<Vec<Entry>> = OnceLock::new();

impl PlayChannel {
    /// Maximum bytes per message, from the client (1..=32767) and to the
    /// client (1..=1048576). The channel identifier is excluded from both.
    pub const fn new(name: &'static str, incoming: usize, outgoing: usize) -> Self {
        Self {
            name,
            incoming,
            outgoing,
            slot: OnceLock::new(),
        }
    }

    /// Reserve this namespaced identifier for a single synchronous receiver.
    /// A conflicting codec from another mod causes Fabric startup to fail.
    pub fn register(
        &'static self,
        receiver: Receiver,
    ) -> std::result::Result<(), RegistrationError> {
        if !fabric_bindings::SERVER_PLAY {
            let _: Result<()> = fabric_bindings::omitted("__rustfabric_use_v2[server.play]__");
        }
        let mut pending = STAGING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.insert(&mut pending, receiver)
    }

    fn insert(
        &'static self,
        pending: &mut Option<Vec<Entry>>,
        receiver: Receiver,
    ) -> std::result::Result<(), RegistrationError> {
        let entries = pending.as_mut().ok_or(RegistrationError::Late)?;
        if self.name.len() > 256
            || !valid_node(self.name)
            || matches!(self.name, "minecraft:register" | "minecraft:unregister")
        {
            return Err(RegistrationError::InvalidName);
        }
        if !(1..=32767).contains(&self.incoming) || !(1..=1048576).contains(&self.outgoing) {
            return Err(RegistrationError::InvalidLimits);
        }
        if entries.iter().any(|(channel, _)| channel.name == self.name) {
            return Err(RegistrationError::Duplicate);
        }
        let slot = i32::try_from(entries.len()).map_err(|_| RegistrationError::TooMany)?;
        self.slot
            .set(slot)
            .map_err(|_| RegistrationError::Duplicate)?;
        entries.push((self, receiver));
        Ok(())
    }

    /// Current session for this player, including peers without a channel
    /// announcement. Returns None for console, stale or inactive sources.
    pub fn connection(&self, ctx: &mut Context<'_, '_>) -> Result<Option<PlayConnection>> {
        if self.slot.get().is_none() {
            return Ok(None);
        }
        let token = ctx
            .env
            .call_method(ctx.raw, jni_str!("playConnection"), jni_sig!("()J"), &[])?
            .j()?;
        Ok((token > 0).then_some(PlayConnection(token)))
    }

    /// Send to the same live player only if the peer supports this channel.
    /// Returns false on an absent registration, unsupported or stale session.
    pub fn send(
        &self,
        ctx: &mut Context<'_, '_>,
        peer: PlayConnection,
        data: &[u8],
    ) -> Result<bool> {
        self.send_payload(ctx, peer, data, false)
    }

    /// Skip the channel announcement check only after explicit negotiation
    /// with the peer. Live player and connection checks still apply.
    pub fn send_unannounced(
        &self,
        ctx: &mut Context<'_, '_>,
        peer: PlayConnection,
        data: &[u8],
    ) -> Result<bool> {
        self.send_payload(ctx, peer, data, true)
    }

    fn send_payload(
        &self,
        ctx: &mut Context<'_, '_>,
        peer: PlayConnection,
        data: &[u8],
        unannounced: bool,
    ) -> Result<bool> {
        let Some(&slot) = self.slot.get() else {
            return Ok(false);
        };
        if data.len() > self.outgoing {
            return Err(invalid());
        }
        let payload = Auto::new(ctx.env.byte_array_from_slice(data)?);
        ctx.env
            .call_method(
                ctx.raw,
                jni_str!("sendPlay"),
                jni_sig!("(IJ[BZ)Z"),
                &[
                    JValue::Int(slot),
                    JValue::Long(peer.0),
                    JValue::Object(&payload),
                    JValue::Bool(unannounced),
                ],
            )?
            .z()
    }
}

fn install(env: &mut Env<'_>, bridge: &JClass<'_>) -> Result<()> {
    let entries = STAGING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or_else(invalid)?;
    ACTIVE.set(entries).map_err(|_| invalid())?;
    for (channel, _) in ACTIVE.get().ok_or_else(invalid)? {
        let name = Auto::new(env.new_string(channel.name)?);
        env.call_static_method(
            bridge,
            jni_str!("registerPlay"),
            jni_sig!("(ILjava/lang/String;II)V"),
            &[
                JValue::Int(*channel.slot.get().ok_or_else(invalid)?),
                JValue::Object(&name),
                JValue::Int(channel.incoming as i32),
                JValue::Int(channel.outgoing as i32),
            ],
        )?;
    }
    Ok(())
}

/// Called by the per-mod bridge after common initialization and on receipt.
#[doc(hidden)]
pub fn dispatch<'local>(
    env: &mut Env<'local>,
    class: JClass<'local>,
    context: JObject<'local>,
    slot: i32,
    token: i64,
    data: JByteArray<'local>,
) -> Result<()> {
    if slot == -1 && context.is_null() && token == 0 && data.is_null() {
        return install(env, &class);
    }
    let (channel, receive) = ACTIVE
        .get()
        .and_then(|table| table.get(slot as usize))
        .ok_or_else(invalid)?;
    if context.is_null() || token <= 0 || data.is_null() || data.len(env)? > channel.incoming {
        return Err(invalid());
    }
    let bytes = env.convert_byte_array(&data)?;
    let mut source = Context {
        env,
        bridge: &class,
        raw: &context,
        redirected: false,
    };
    receive(&mut source, PlayConnection(token), &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_limits_and_unique_slots_are_checked_before_publication() {
        static A: PlayChannel = PlayChannel::new("mod:foo/bar", 32767, 1048576);
        static B: PlayChannel = PlayChannel::new("mod:foo/bar", 1, 1);
        static C: PlayChannel = PlayChannel::new("mod:other", 1, 1);
        let mut pending = Some(Vec::new());
        let receive: Receiver = |_, _, _| Ok(());
        assert_eq!(A.insert(&mut pending, receive), Ok(()));
        assert_eq!(
            B.insert(&mut pending, receive),
            Err(RegistrationError::Duplicate)
        );
        assert_eq!(C.insert(&mut pending, receive), Ok(()));
        assert_eq!(A.slot.get(), Some(&0));
        assert_eq!(B.slot.get(), None);
        assert_eq!(C.slot.get(), Some(&1));
        for name in [
            "no_namespace",
            "Bad:name",
            "a:",
            ":b",
            "a:v|4",
            "minecraft:register",
            "minecraft:unregister",
        ] {
            let channel = Box::leak(Box::new(PlayChannel::new(name, 1, 1)));
            assert_eq!(
                channel.insert(&mut pending, receive),
                Err(RegistrationError::InvalidName)
            );
        }
        for (incoming, outgoing) in [(0, 1), (1, 0), (32768, 1), (1, 1048577)] {
            let channel = Box::leak(Box::new(PlayChannel::new("mod:a", incoming, outgoing)));
            assert_eq!(
                channel.insert(&mut pending, receive),
                Err(RegistrationError::InvalidLimits)
            );
        }
        assert_eq!(pending.take().unwrap().len(), 2);
        assert_eq!(
            B.insert(&mut pending, receive),
            Err(RegistrationError::Late)
        );
    }
}
