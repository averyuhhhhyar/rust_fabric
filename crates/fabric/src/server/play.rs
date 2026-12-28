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
pub(crate) mod client;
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
    owner: Option<&'static str>,
    slot: OnceLock<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationError {
    InvalidName,
    InvalidLimits,
    InvalidOwner,
    Duplicate,
    Late,
    TooMany,
}

impl fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidName => "invalid or reserved PLAY channel identifier",
            Self::InvalidLimits => "invalid PLAY payload size limits",
            Self::InvalidOwner => "invalid PLAY channel owner mod ID",
            Self::Duplicate => "PLAY channel is already registered",
            Self::Late => "register PLAY codecs and server receivers in common initialization and client receivers in client initialization",
            Self::TooMany => "too many registered PLAY channels",
        })
    }
}

impl std::error::Error for RegistrationError {}

type Entry = (&'static PlayChannel, Option<Receiver>);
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
            owner: None,
            slot: OnceLock::new(),
        }
    }

    /// Leave this channel to another mod if Fabric Loader reports it present.
    /// Checked once at common initialization, regardless of mod load order.
    /// No codecs or receiver are installed on behalf of an omitted channel.
    /// Such a channel returns None from connection and false from both sends.
    /// This does not redirect traffic to the other mod.
    #[must_use]
    pub const fn unless_mod_loaded(mut self, owner: &'static str) -> Self {
        self.owner = Some(owner);
        self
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
        self.stage(Some(receiver))
    }
    fn stage(
        &'static self,
        receiver: Option<Receiver>,
    ) -> std::result::Result<(), RegistrationError> {
        let mut pending = STAGING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.insert(&mut pending, receiver)
    }

    fn insert(
        &'static self,
        pending: &mut Option<Vec<Entry>>,
        receiver: Option<Receiver>,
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
        if let Some(owner) = self.owner
            && (!(2..=64).contains(&owner.len())
                || !owner.as_bytes()[0].is_ascii_lowercase()
                || !owner.bytes().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_')
                }))
        {
            return Err(RegistrationError::InvalidOwner);
        }
        if entries.iter().any(|(channel, _)| channel.name == self.name) {
            return Err(RegistrationError::Duplicate);
        }
        // The client dispatch slot is -3 - index. MIN is reserved as invalid.
        if entries.len() > (i32::MAX - 3) as usize {
            return Err(RegistrationError::TooMany);
        }
        entries.push((self, receiver));
        Ok(())
    }

    /// Whether this mod installed its own codecs. Registration
    /// completes after the Rust common initializer returns. A channel left
    /// to another mod remains inactive for the entire process.
    pub fn is_registered(&self) -> bool {
        self.active_slot().is_some()
    }

    // ACTIVE is published only after every codec has been installed and all
    // slot indices are final. A concurrent reader cannot use a partial table.
    fn active_slot(&self) -> Option<i32> {
        ACTIVE.get()?;
        self.slot.get().copied()
    }

    // Do not cross into the JVM or allocate a payload for a skipped channel.
    fn with_slot<T>(&self, missing: T, call: impl FnOnce(i32) -> Result<T>) -> Result<T> {
        match self.active_slot() {
            Some(slot) => call(slot),
            None => Ok(missing),
        }
    }

    /// Current session for this player, including peers without a channel
    /// announcement. Returns None for console, stale or inactive sources.
    pub fn connection(&self, ctx: &mut Context<'_, '_>) -> Result<Option<PlayConnection>> {
        self.with_slot(None, |_| {
            let token = ctx
                .env
                .call_method(ctx.raw, jni_str!("playConnection"), jni_sig!("()J"), &[])?
                .j()?;
            Ok((token > 0).then_some(PlayConnection(token)))
        })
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
        self.with_slot(false, |slot| {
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
        })
    }
}

// Publish compact indices only for the channels Fabric actually installed.
// STAGING has already been sealed. No lock is held across Java registration.
fn activate(
    entries: Vec<Entry>,
    mut register: impl FnMut(i32, &PlayChannel, bool) -> Result<bool>,
) -> Result<Vec<Entry>> {
    let mut active = Vec::with_capacity(entries.len());
    for (channel, receive) in entries {
        let slot = i32::try_from(active.len()).map_err(|_| invalid())?;
        if register(slot, channel, receive.is_some())? {
            active.push((channel, receive));
        }
    }
    // A Java exception on any registration leaves every channel unassigned.
    for (slot, (channel, _)) in active.iter().enumerate() {
        channel.slot.set(slot as i32).map_err(|_| invalid())?;
    }
    Ok(active)
}

fn install(env: &mut Env<'_>, bridge: &JClass<'_>) -> Result<()> {
    let entries = STAGING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .ok_or_else(invalid)?;
    let active = activate(entries, |slot, channel, server| {
        let name = Auto::new(env.new_string(channel.name)?);
        let owner = Auto::new(match channel.owner {
            Some(id) => env.new_string(id)?.into(),
            None => JObject::null(),
        });
        env.call_static_method(
            bridge,
            if server {
                jni_str!("registerPlay")
            } else {
                jni_str!("registerPlayCodecs")
            },
            jni_sig!("(ILjava/lang/String;IILjava/lang/String;)Z"),
            &[
                JValue::Int(slot),
                JValue::Object(&name),
                JValue::Int(channel.incoming as i32),
                JValue::Int(channel.outgoing as i32),
                JValue::Object(&owner),
            ],
        )?
        .z()
    })?;
    ACTIVE.set(active).map_err(|_| invalid())
}

// A nested receiver gets its own frame. Copy short packets without allocating
// a Vec or holding a JNI array pin while user code calls back into Java.
fn with_payload<'local>(
    env: &mut Env<'local>,
    data: &JByteArray<'local>,
    maximum: usize,
    receive: impl FnOnce(&mut Env<'local>, &[u8]) -> Result<()>,
) -> Result<()> {
    const INLINE: usize = 256;
    if data.is_null() {
        return Err(invalid());
    }
    let len = data.len(env)?;
    if len > maximum {
        return Err(invalid());
    }
    if len == 0 {
        return receive(env, &[]);
    }
    if len <= INLINE {
        let mut bytes = [0_i8; INLINE];
        data.get_region(env, 0, &mut bytes[..len])?;
        return receive(env, &bytes.map(i8::cast_unsigned)[..len]);
    }
    let bytes = env.convert_byte_array(data)?;
    receive(env, &bytes)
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
    if fabric_bindings::CLIENT_PLAY && slot <= -2 {
        return client::dispatch(env, class, context, slot, token, data);
    }
    let (channel, receive) = ACTIVE
        .get()
        .and_then(|table| table.get(slot as usize))
        .ok_or_else(invalid)?;
    let receive = receive.ok_or_else(invalid)?;
    if context.is_null() || token <= 0 {
        return Err(invalid());
    }
    with_payload(env, &data, channel.incoming, |env, bytes| {
        let mut source = Context {
            env,
            bridge: &class,
            raw: &context,
            redirected: false,
        };
        receive(&mut source, PlayConnection(token), bytes)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omitted_channel_never_aliases_active_receiver_or_enters_java() {
        static A: PlayChannel = PlayChannel::new("mod:left", 8, 8);
        static B: PlayChannel =
            PlayChannel::new("mod:middle", 8, 8).unless_mod_loaded("other_owner");
        static ALIAS: PlayChannel = PlayChannel::new("mod:middle", 8, 8);
        static C: PlayChannel =
            PlayChannel::new("mod:right", 8, 8).unless_mod_loaded("absent-owner");
        static BAD: PlayChannel = PlayChannel::new("mod:bad", 8, 8).unless_mod_loaded("Invalid");
        let mut pending = Some(Vec::new());
        let receive: Receiver = |_, _, _| Ok(());
        assert_eq!(
            BAD.insert(&mut pending, Some(receive)),
            Err(RegistrationError::InvalidOwner)
        );
        for channel in [&A, &B, &C] {
            channel.insert(&mut pending, Some(receive)).unwrap();
        }
        assert_eq!(
            ALIAS.insert(&mut pending, Some(receive)),
            Err(RegistrationError::Duplicate)
        );
        let mut attempted = Vec::new();
        let active = activate(pending.take().unwrap(), |slot, channel, server| {
            assert!(server);
            attempted.push((slot, channel.name));
            Ok(channel.owner != Some("other_owner"))
        })
        .unwrap();
        assert_eq!(
            attempted,
            [(0, "mod:left"), (1, "mod:middle"), (1, "mod:right")]
        );
        assert_eq!(active.len(), 2);
        assert_eq!(active[1].0.name, "mod:right");
        assert!(!A.is_registered() && !B.is_registered() && !C.is_registered());
        assert_eq!(B.slot.get(), None);
        assert_eq!(A.slot.get(), Some(&0));
        assert_eq!(C.slot.get(), Some(&1));
        assert_eq!(
            B.insert(&mut pending, Some(receive)),
            Err(RegistrationError::Late)
        );
        assert!(!B.with_slot(false, |_| panic!("called send")).unwrap());
        assert!(
            B.with_slot(None::<PlayConnection>, |_| panic!("called connection"))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn failed_registration_never_exposes_an_earlier_channel() {
        static A: PlayChannel = PlayChannel::new("mod:first", 8, 8);
        static B: PlayChannel = PlayChannel::new("mod:fails", 8, 8);
        static C: PlayChannel = PlayChannel::new("mod:last", 8, 8);
        let receive: Receiver = |_, _, _| Ok(());
        let mut attempts = 0;
        let result = activate(
            vec![(&A, Some(receive)), (&B, None), (&C, Some(receive))],
            |slot, _, server| {
                assert_eq!(server, slot != 1);
                attempts += 1;
                if slot == 0 {
                    return Ok(true);
                }
                std::thread::scope(|scope| {
                    scope.spawn(|| {
                        assert!(A.slot.get().is_none());
                        assert!(!A.is_registered());
                        assert!(!A.with_slot(false, |_| panic!("used partial slot")).unwrap());
                    });
                });
                Err(invalid())
            },
        );
        assert!(result.is_err());
        assert_eq!(attempts, 2);
        for channel in [&A, &B, &C] {
            assert!(channel.slot.get().is_none());
            assert!(!channel.is_registered());
        }
    }

    #[test]
    fn racing_registration_cannot_share_a_slot() {
        static A: PlayChannel = PlayChannel::new("mod:duplicate", 8, 8);
        static B: PlayChannel = PlayChannel::new("mod:duplicate", 8, 8);
        static C: PlayChannel = PlayChannel::new("mod:other", 8, 8);
        let staging = Mutex::new(Some(Vec::new()));
        let barrier = std::sync::Barrier::new(3);
        std::thread::scope(|scope| {
            let staging = &staging;
            let barrier = &barrier;
            let jobs = [&A, &B, &C].map(|channel| {
                scope.spawn(move || {
                    barrier.wait();
                    channel.insert(&mut staging.lock().unwrap(), Some(|_, _, _| Ok(())))
                })
            });
            let [a, b, c] = jobs.map(|job| job.join().unwrap());
            assert_eq!(c, Ok(()));
            assert!(matches!(
                (a, b),
                (Ok(()), Err(RegistrationError::Duplicate))
                    | (Err(RegistrationError::Duplicate), Ok(()))
            ));
        });
        let active = activate(staging.into_inner().unwrap().unwrap(), |_, _, _| Ok(true)).unwrap();
        assert_eq!(active.len(), 2);
        for (slot, (channel, _)) in active.iter().enumerate() {
            assert_eq!(channel.slot.get(), Some(&(slot as i32)));
        }
        assert_ne!(A.slot.get().is_some(), B.slot.get().is_some());
    }

    #[test]
    fn names_limits_and_unique_slots_are_checked_before_publication() {
        static A: PlayChannel = PlayChannel::new("mod:foo/bar", 32767, 1048576);
        static B: PlayChannel = PlayChannel::new("mod:foo/bar", 1, 1);
        static C: PlayChannel = PlayChannel::new("mod:other", 1, 1);
        let mut pending = Some(Vec::new());
        let receive: Receiver = |_, _, _| Ok(());
        assert_eq!(A.insert(&mut pending, Some(receive)), Ok(()));
        assert_eq!(
            B.insert(&mut pending, Some(receive)),
            Err(RegistrationError::Duplicate)
        );
        assert_eq!(C.insert(&mut pending, Some(receive)), Ok(()));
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
                channel.insert(&mut pending, Some(receive)),
                Err(RegistrationError::InvalidName)
            );
        }
        for (incoming, outgoing) in [(0, 1), (1, 0), (32768, 1), (1, 1048577)] {
            let channel = Box::leak(Box::new(PlayChannel::new("mod:a", incoming, outgoing)));
            assert_eq!(
                channel.insert(&mut pending, Some(receive)),
                Err(RegistrationError::InvalidLimits)
            );
        }
        let active = activate(pending.take().unwrap(), |_, _, _| Ok(true)).unwrap();
        assert_eq!(active.len(), 2);
        assert_eq!(A.slot.get(), Some(&0));
        assert_eq!(B.slot.get(), None);
        assert_eq!(C.slot.get(), Some(&1));
        assert_eq!(
            B.insert(&mut pending, Some(receive)),
            Err(RegistrationError::Late)
        );
    }
}
