//! One server-side Brigadier dispatcher for the commands in a mod.
//!
//! ```no_run
//! use fabric::server::commands::{Command, register};
//! # fn install() -> Result<(), fabric::server::commands::RegistrationError> {
//! register(Command::new("echo", |source, _, words| {
//!     source.reply(words, 0x55ff55)?;
//!     Ok(1)
//! }).permission("example:echo"))?;
//! # Ok(())
//! # }
//! ```
mod levels;
mod updates;
use super::brigadier::Suggestions;
use crate::Result;
use jni::{
    Env, JValue,
    errors::{Error, JniError},
    jni_sig, jni_str,
    objects::{Auto, JCharArray, JClass, JDoubleArray, JIntArray, JObject, JString},
};
pub use levels::LevelInfo;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::{LazyLock, RwLock},
};
pub use updates::BlockUpdates;

/// Literal and unparsed argument tail, excluding the leading slash used by
/// Minecraft. Register "/brush" if a player should type "//brush".
pub type Execute = fn(&mut Context<'_, '_>, &str, &str) -> Result<i32>;
/// Completion candidates for the last word of a command's argument tail.
pub type Suggest = fn(&mut Context<'_, '_>, &str, &str) -> Result<Vec<String>>;
/// Completion candidates with an explicit replacement boundary.
pub type Complete = fn(&mut Context<'_, '_>, &str, &str) -> Result<Suggestions>;

#[derive(Clone, Copy)]
enum Completion {
    Word(Suggest),
    Range(Complete),
}

/// The command tree and the execution guard use the same access rule.
/// Each Fabric node falls back to game-master access when no mod decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Public,
    Moderator,
    Operator,
    Admin,
    Owner,
    Node(&'static str),
    AnyOf(&'static [&'static str]),
    AllOf(&'static [&'static str]),
}

impl Permission {
    /// Map a vanilla permission level from 0 through 4.
    pub const fn level<const N: u8>() -> Self {
        const { assert!(N <= 4, "permission level must be between 0 and 4") };
        match N {
            0 => Self::Public,
            1 => Self::Moderator,
            2 => Self::Operator,
            3 => Self::Admin,
            _ => Self::Owner,
        }
    }

    fn validate(self) -> std::result::Result<(), RegistrationError> {
        let check = |node| {
            if valid_node(node) {
                Ok(())
            } else {
                Err(RegistrationError::InvalidPermission(node))
            }
        };
        match self {
            Self::Node(node) => check(node),
            Self::AllOf([]) | Self::AnyOf([]) => Err(RegistrationError::EmptyPermissions),
            Self::AllOf(nodes) | Self::AnyOf(nodes) => nodes.iter().copied().try_for_each(check),
            _ => Ok(()),
        }
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Public => f.write_str("public"),
            Self::Moderator => f.write_str("moderator"),
            Self::Operator => f.write_str("operator"),
            Self::Admin => f.write_str("admin"),
            Self::Owner => f.write_str("owner"),
            Self::Node(node) => f.write_str(node),
            Self::AllOf(nodes) | Self::AnyOf(nodes) => {
                f.write_str(if matches!(self, Self::AllOf(_)) {
                    "&"
                } else {
                    "|"
                })?;
                f.write_str(&nodes.join(","))
            }
        }
    }
}

/// A command is operator-only by default. Declaring a Fabric permission node
/// uses game-master access as its default when no permission mod decides.
#[derive(Clone, Copy)]
pub struct Command {
    literal: &'static str,
    aliases: &'static [&'static str],
    access: Permission,
    execute: Execute,
    suggest: Option<Completion>,
}

impl Command {
    pub const fn new(literal: &'static str, execute: Execute) -> Self {
        Self {
            literal,
            execute,
            aliases: &[],
            access: Permission::Operator,
            suggest: None,
        }
    }

    #[must_use]
    pub const fn aliases(mut self, aliases: &'static [&'static str]) -> Self {
        self.aliases = aliases;
        self
    }

    #[must_use]
    pub const fn requires(mut self, permission: Permission) -> Self {
        self.access = permission;
        self
    }

    #[must_use]
    pub const fn public(self) -> Self {
        self.requires(Permission::Public)
    }

    #[must_use]
    pub const fn permission(self, node: &'static str) -> Self {
        self.requires(Permission::Node(node))
    }

    #[must_use]
    pub const fn suggestions(mut self, suggest: Suggest) -> Self {
        self.suggest = Some(Completion::Word(suggest));
        self
    }

    #[must_use]
    pub const fn complete(mut self, suggest: Complete) -> Self {
        self.suggest = Some(Completion::Range(suggest));
        self
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum RegistrationError {
    EmptyOrInvalidLiteral(&'static str),
    InvalidPermission(&'static str),
    EmptyPermissions,
    Duplicate(&'static str),
}

impl fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyOrInvalidLiteral(name) => write!(f, "invalid command literal {name:?}"),
            Self::InvalidPermission(node) => write!(f, "invalid permission identifier {node:?}"),
            Self::EmptyPermissions => f.write_str("permission group must contain a node"),
            Self::Duplicate(name) => write!(f, "command {name:?} already registered"),
        }
    }
}

impl std::error::Error for RegistrationError {}

type Registry = BTreeMap<&'static str, Command>;
static COMMANDS: LazyLock<RwLock<Registry>> = LazyLock::new(RwLock::default);

pub(super) fn valid_node(node: &str) -> bool {
    let Some((namespace, path)) = node.split_once(':') else {
        return false;
    };
    let valid = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(&c);
    !namespace.is_empty()
        && !path.is_empty()
        && namespace.bytes().all(valid)
        && path.bytes().all(|c| c == b'/' || valid(c))
}

fn insert(commands: &mut Registry, command: Command) -> std::result::Result<(), RegistrationError> {
    command.access.validate()?;
    let mut names = BTreeSet::new();
    for name in std::iter::once(command.literal).chain(command.aliases.iter().copied()) {
        if name.is_empty() || name.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(RegistrationError::EmptyOrInvalidLiteral(name));
        }
        if commands.contains_key(name) || !names.insert(name) {
            return Err(RegistrationError::Duplicate(name));
        }
    }
    // Publish every alias or none. Keep the invoked literal for usage text.
    for literal in names {
        commands.insert(
            literal,
            Command {
                literal,
                aliases: &[],
                ..command
            },
        );
    }
    Ok(())
}

/// Register one command before Fabric builds the server's dispatcher.
/// Each dispatcher reload receives a fresh snapshot. A mod observing
/// `CommandRegistrationCallback::EVENT` can add commands before that snapshot.
/// Registration is mod-wide, so add each literal once, including across reloads.
pub fn register(command: Command) -> std::result::Result<(), RegistrationError> {
    if !fabric_bindings::COMMANDS {
        let _: Result<()> = fabric_bindings::omitted("__rustfabric_use_v2[server.commands]__");
    }
    let mut registry = COMMANDS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    insert(&mut registry, command)
}

pub(super) fn invalid() -> Error {
    Error::JniCall(JniError::InvalidArguments)
}

/// A command's live server context. All Java references expire on return.
pub struct Context<'frame, 'local> {
    pub(super) env: &'frame mut Env<'local>,
    pub(super) bridge: &'frame JClass<'local>,
    pub(super) raw: &'frame JObject<'local>,
    pub(super) redirected: bool,
}

/// Borrow the command and bulk world APIs for this server player's callback.
/// Returns None on the client or outside the player's server thread. The
/// callback must check its own permissions before changing game state.
///
/// Read any other event views before calling this helper. It borrows the
/// current JNI frame exclusively and cannot be used on parallel workers.
/// A nested read of another view from this frame returns `FabricError::TryLock`.
/// Calls through the supplied command context can still use the environment.
pub fn with_player<R>(
    player: &fabric_bindings::Player<'_, '_>,
    run: impl FnOnce(&mut Context<'_, '_>) -> Result<R>,
) -> Result<Option<R>> {
    player.with_java(|java, player| with_java_player(java, player.as_ref(), run))
}

/// As [`with_player`], for callbacks whose parameter is already a server
/// player, including `ServerPlayerEvents` and the server's online list.
pub fn with_server_player<R>(
    player: &fabric_bindings::ServerPlayer<'_, '_>,
    run: impl FnOnce(&mut Context<'_, '_>) -> Result<R>,
) -> Result<Option<R>> {
    player.with_java(|java, player| with_java_player(java, player.as_ref(), run))
}

/// Borrow a command context in a synchronous Java export that receives a player object.
///
/// The caller must be on the player's server thread. A null, non-player, client
/// player or mismatched command source returns `None`. This does not authorize
/// commands or check PLAY negotiation. Use the live channel's connection token
/// for a reply. Neither the player nor the returned context can leave the frame.
pub fn with_java_player<'local, R>(
    java: &mut fabric_bindings::java::Java<'_, 'local>,
    player: &JObject<'local>,
    run: impl FnOnce(&mut Context<'_, '_>) -> Result<R>,
) -> Result<Option<R>> {
    if !fabric_bindings::SERVER_PLAYER_CONTEXT {
        // Keep the continuation live so discovery also visits the callback.
        fabric_bindings::omitted::<()>("__rustfabric_use_v2[server.player_context]__")?;
    }
    let context = Auto::new(
        java.env
            .call_static_method(
                java.bridge,
                jni_str!("playerCommandSource"),
                jni_sig!("(Ljava/lang/Object;)Ljava/lang/Object;"),
                &[JValue::Object(player)],
            )?
            .l()?,
    );
    if context.is_null() {
        return Ok(None);
    }
    run(&mut Context {
        env: java.env,
        bridge: java.bridge,
        raw: &context,
        redirected: false,
    })
    .map(Some)
}

/// Part of a literal chat message. None inherits the default chat color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span<'a> {
    pub text: &'a str,
    pub color: Option<u32>,
}

/// Position and rotation at dispatch time. Coordinates retain sub-block precision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub min_y: i32,
    pub max_y: i32,
}

impl<'local> Context<'_, 'local> {
    /// Call typed `#[fabric::java_method]` bindings on the command thread.
    /// The callback borrows this context exclusively. Propagate JNI errors
    /// with `?`, since Java may have an exception pending. Return owned
    /// data and keep all local references inside the callback.
    ///
    /// ```compile_fail
    /// use fabric::{Result,java::JObject,server::commands::Context};
    /// fn escape(source:&mut Context)->Result<JObject<'static>>{
    ///     source.with_java(|java| Ok(java.env.new_string("local")?.into()))
    /// }
    /// ```
    ///
    /// ```compile_fail
    /// use fabric::{Result,server::commands::Context};
    /// fn reenter(source:&mut Context)->Result<String>{
    ///     source.with_java(|_| source.dimension())
    /// }
    /// ```
    pub fn with_java<R>(
        &mut self,
        run: impl FnOnce(&mut fabric_bindings::java::Java<'_, '_>) -> Result<R>,
    ) -> Result<R> {
        run(&mut fabric_bindings::java::Java {
            env: self.env,
            bridge: self.bridge,
        })
    }

    /// True for an execution nested under a redirect such as /execute run.
    pub fn redirected(&self) -> bool {
        self.redirected
    }

    pub(super) fn string(&mut self, object: JObject<'local>) -> Result<String> {
        let value = Auto::new(self.env.cast_local::<JString>(object)?);
        value.try_to_string(self.env)
    }

    /// Absolute coordinates, orientation and the dimension's inclusive build limits.
    pub fn position(&mut self) -> Result<Position> {
        let obj = self
            .env
            .call_method(self.raw, jni_str!("position"), jni_sig!("()[D"), &[])?
            .l()?;
        let values = Auto::new(self.env.cast_local::<JDoubleArray>(obj)?);
        let mut data = [0.; 7];
        values.get_region(self.env, 0, &mut data)?;
        Ok(Position {
            x: data[0],
            y: data[1],
            z: data[2],
            yaw: data[3] as f32,
            pitch: data[4] as f32,
            min_y: data[5] as i32,
            max_y: data[6] as i32,
        })
    }

    /// Move the executing player within their dimension, retaining rotation.
    /// Returns false for non-player sources and invalid destination coordinates.
    pub fn teleport_player(&mut self, x: f64, y: f64, z: f64) -> Result<bool> {
        if !spawnable(x, y, z) {
            return Ok(false);
        }
        self.env
            .call_method(
                self.raw,
                jni_str!("teleportPlayer"),
                jni_sig!("(DDD)Z"),
                &[x, y, z].map(JValue::Double),
            )?
            .z()
    }

    /// Return the player UUID, or None for command blocks and console sources.
    pub fn player_id(&mut self) -> Result<Option<String>> {
        let id = self
            .env
            .call_method(
                self.raw,
                jni_str!("playerId"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        if id.is_null() {
            return Ok(None);
        }
        self.string(id).map(Some)
    }

    /// Command source's dimension key, for example minecraft:overworld.
    pub fn dimension(&mut self) -> Result<String> {
        let key = self
            .env
            .call_method(
                self.raw,
                jni_str!("dimension"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        self.string(key)
    }

    /// Resolve a Fabric permission node, falling back to game-master level.
    pub fn has_permission(&mut self, node: &str) -> Result<bool> {
        if !fabric_bindings::SERVER_PERMISSIONS {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.permissions]__");
        }
        if !valid_node(node) {
            return Err(invalid());
        }
        let node = Auto::new(self.env.new_string(node)?);
        self.env
            .call_method(
                self.raw,
                jni_str!("permitted"),
                jni_sig!("(Ljava/lang/String;)Z"),
                &[JValue::Object(&node)],
            )?
            .z()
    }

    /// Send literal text to the actor. The low 24 bits encode the RGB color.
    pub fn reply(&mut self, message: &str, rgb: u32) -> Result<()> {
        let message = Auto::new(self.env.new_string(message)?);
        self.reply_string(&message, rgb)
    }

    /// Send literal Java text, preserving all UTF-16 code units including
    /// isolated surrogates. Use [Self::reply] for ordinary Rust strings.
    /// The low 24 bits encode the RGB color.
    pub fn reply_utf16(&mut self, units: &[u16], rgb: u32) -> Result<()> {
        let chars = Auto::new(JCharArray::new(self.env, units.len())?);
        chars.set_region(self.env, 0, units)?;
        let message = Auto::new(self.env.new_object(
            jni_str!("java/lang/String"),
            jni_sig!("([C)V"),
            &[JValue::Object(&chars)],
        )?);
        self.reply_string(&message, rgb)
    }

    fn reply_string(&mut self, message: &JObject<'_>, rgb: u32) -> Result<()> {
        self.env
            .call_method(
                self.raw,
                jni_str!("reply"),
                jni_sig!("(Ljava/lang/String;I)V"),
                &[
                    JValue::Object(message),
                    JValue::Int((rgb & 0xffffff) as i32),
                ],
            )?
            .v()
    }

    /// Send several colors as one literal message with one Java call.
    pub fn reply_styled(&mut self, spans: &[Span<'_>]) -> Result<()> {
        let (text, runs) = styled_text(spans)?;
        let text = Auto::new(self.env.new_string(text)?);
        let styles = Auto::new(JIntArray::new(self.env, runs.len())?);
        styles.set_region(self.env, 0, &runs)?;
        self.env
            .call_method(
                self.raw,
                jni_str!("replyStyled"),
                jni_sig!("(Ljava/lang/String;[I)V"),
                &[JValue::Object(&text), JValue::Object(&styles)],
            )?
            .v()
    }
}

pub(crate) fn describe(env: &mut Env<'_>, raw: &JObject<'_>) -> Result<()> {
    let rows = list(
        &COMMANDS
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    publish(env, raw, &rows)
}

fn publish(env: &mut Env<'_>, raw: &JObject<'_>, rows: &str) -> Result<()> {
    let rows = Auto::new(env.new_string(rows)?);
    env.call_method(
        raw,
        jni_str!("publish"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&rows)],
    )?
    .v()
}

// Level.isInSpawnableBounds is inclusive at the negative world edge only.
fn spawnable(x: f64, y: f64, z: f64) -> bool {
    let horizontal = -30_000_000.0..30_000_000.0;
    let vertical = -20_000_000.0..20_000_000.0;
    horizontal.contains(&x) && vertical.contains(&y) && horizontal.contains(&z)
}

fn styled_text(spans: &[Span<'_>]) -> Result<(String, Vec<i32>)> {
    let mut text = String::new();
    let mut runs = Vec::with_capacity(spans.len() * 2);
    let mut end = 0usize;
    for span in spans {
        text.push_str(span.text);
        end += span.text.encode_utf16().count();
        runs.push(i32::try_from(end).map_err(|_| invalid())?);
        runs.push(span.color.map_or(-1, |rgb| (rgb & 0xffffff) as i32));
    }
    Ok((text, runs))
}

fn list(commands: &Registry) -> String {
    use std::fmt::Write;
    let mut rows = String::new();
    for command in commands.values() {
        let _ = writeln!(rows, "{}\t{}", command.literal, command.access);
    }
    rows
}

/// Called only by the per-mod JNI export in the generated initializer.
#[doc(hidden)]
pub fn dispatch<'local>(
    env: &mut Env<'local>,
    bridge: JClass<'local>,
    raw: JObject<'local>,
    action: i32,
    literal: JString<'local>,
    args: JString<'local>,
) -> Result<i32> {
    // Never hold the registry lock over an invocation or an upcall into Java.
    let registry = || {
        COMMANDS
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    let mut source = Context {
        env,
        raw: &raw,
        bridge: &bridge,
        redirected: action == 3,
    };
    if action == 0 {
        // A full API build can load with no commands. The bootstrap probe
        // must not resolve Minecraft server classes in that case.
        if source.raw.is_null() {
            return Ok(i32::from(!registry().is_empty()));
        }
        describe(source.env, source.raw)?;
        return Ok(0);
    }
    let literal = literal.try_to_string(source.env)?;
    let args = args.try_to_string(source.env)?;
    let command = registry()
        .get(literal.as_str())
        .copied()
        .ok_or_else(invalid)?;
    match action {
        1 | 3 => (command.execute)(&mut source, &literal, &args),
        2 => {
            if let Some(handler) = command.suggest {
                let (start, words) = match handler {
                    Completion::Word(f) => (0, f(&mut source, &literal, &args)?),
                    Completion::Range(f) => f(&mut source, &literal, &args)?.into_java(&args)?,
                };
                if words.iter().any(|word| word.contains(['\r', '\n'])) {
                    return Err(invalid());
                }
                publish(source.env, source.raw, &words.join("\n"))?;
                return Ok(start);
            }
            Ok(0)
        }
        _ => Err(invalid()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn teleport_uses_half_open_bounds_on_all_axes() {
        for (axis, limit) in [30_000_000_f64, 20_000_000., 30_000_000.]
            .into_iter()
            .enumerate()
        {
            let valid = |value| {
                let mut xyz = [0.; 3];
                xyz[axis] = value;
                spawnable(xyz[0], xyz[1], xyz[2])
            };
            assert!(valid(-limit));
            assert!(valid(limit.next_down()));
            for invalid in [
                (-limit).next_down(),
                limit,
                f64::NAN,
                f64::INFINITY,
                f64::NEG_INFINITY,
            ] {
                assert!(!valid(invalid));
            }
        }
    }

    #[test]
    fn span_offsets_count_java_utf16_code_units() {
        let (text, words) = styled_text(&[
            Span {
                text: "⛏ 🟨",
                color: Some(0xffabcdef),
            },
            Span {
                text: "\n漢",
                color: None,
            },
        ])
        .unwrap();
        assert_eq!(text, "⛏ 🟨\n漢");
        assert_eq!(words, [4, 0xabcdef, 6, -1]);
    }
    #[test]
    fn aliases_publish_atomically_and_keep_the_original_literal() {
        let mut registry = Registry::new();
        let command = Command::new("/sphere", |_, _, _| Ok(1))
            .requires(Permission::AnyOf(&["build:sphere", "build:all"]))
            .aliases(&["/s", "sp"]);
        insert(&mut registry, command).unwrap();
        assert_eq!(
            list(&registry),
            concat!(
                "/s\t|build:sphere,build:all\n",
                "/sphere\t|build:sphere,build:all\n",
                "sp\t|build:sphere,build:all\n"
            )
        );
        for group in [&["free", "/s"], &["dup", "dup"], &["ok", "wrong name"]] {
            let bad = Command::new("/other", |_, _, _| Ok(1)).aliases(group);
            assert!(insert(&mut registry, bad).is_err());
            assert_eq!(registry.len(), 3);
        }
        assert_eq!(Permission::level::<0>(), Permission::Public);
        assert_eq!(Permission::level::<2>(), Permission::Operator);
        assert_eq!(Permission::level::<4>(), Permission::Owner);
        assert_eq!(
            Permission::AnyOf(&[]).validate(),
            Err(RegistrationError::EmptyPermissions)
        );
        assert!(
            Permission::AllOf(&["valid:path", "bad,a:key"])
                .validate()
                .is_err()
        );
        assert!(Permission::AnyOf(&["large:group"; 32]).validate().is_ok());
        assert_eq!(Permission::AllOf(&["a:x", "a:y"]).to_string(), "&a:x,a:y");
    }

    #[test]
    fn registry_rejects_duplicate_literals_and_invalid_access_before_publication() {
        let mut registry = Registry::new();
        let declare = |name| Command::new(name, |_, _, _| Ok(1));
        insert(&mut registry, declare("/fill").permission("build:fill")).unwrap();
        assert_eq!(
            insert(&mut registry, declare("/fill").public()),
            Err(RegistrationError::Duplicate("/fill"))
        );
        assert!(insert(&mut registry, declare("line\nbreak")).is_err());
        assert!(insert(&mut registry, declare("read").permission("admin:")).is_err());
        insert(&mut registry, declare("hello").public()).unwrap();
        insert(&mut registry, declare("remove")).unwrap();
        assert_eq!(
            list(&registry),
            "/fill\tbuild:fill\nhello\tpublic\nremove\toperator\n"
        );
    }
}
