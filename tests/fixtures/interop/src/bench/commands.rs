//! Private controls for the Brigadier dispatch benchmark. Registration appends
//! stable slots. The live table lock is always released before a handler runs.
use fabric::server::brigadier::Input;
use jni::{
    Env, EnvUnowned, JValue,
    errors::{Error, JniError, ThrowRuntimeExAndDefault},
    jni_mangle, jni_sig, jni_str,
    objects::{Auto, JClass, JObject, JString},
};
use std::{
    collections::BTreeMap,
    sync::{LazyLock, OnceLock, RwLock},
};

#[derive(Clone, Copy)]
struct Command {
    literal: &'static str,
    invoke: fn(&str, &str, bool, bool) -> i32,
}

#[derive(Default)]
struct Catalog {
    by_name: BTreeMap<&'static str, Command>,
    by_slot: Vec<Command>,
}

impl Catalog {
    fn insert(&mut self, literal: &'static str) -> Result<(), Error> {
        if literal.is_empty() || self.by_name.contains_key(literal) {
            return Err(invalid());
        }
        let command = Command {
            literal,
            invoke: handle,
        };
        self.by_name.insert(literal, command);
        self.by_slot.push(command);
        Ok(())
    }
}

static LITERALS: OnceLock<String> = OnceLock::new();
static COMMANDS: LazyLock<RwLock<Catalog>> = LazyLock::new(RwLock::default);

fn invalid() -> Error {
    Error::JniCall(JniError::InvalidArguments)
}

#[jni_mangle("rustfabric.bench.Commands")]
pub fn install<'a>(mut env: EnvUnowned<'a>, _: JClass<'a>, literals: JString<'a>) {
    env.with_env(|env| {
        LITERALS
            .set(literals.try_to_string(env)?)
            .map_err(|_| invalid())?;
        let mut catalog = Catalog::default();
        for literal in LITERALS.get().ok_or_else(invalid)?.lines() {
            catalog.insert(literal)?;
        }
        *COMMANDS
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = catalog;
        Ok::<_, Error>(())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

fn handle(literal: &str, args: &str, redirected: bool, flags: bool) -> i32 {
    if literal == "!" {
        return i32::from(
            COMMANDS
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert("/added")
                .is_ok(),
        );
    }
    if literal == "/pos1" {
        let mut cursor = Input::new(args);
        return match (
            cursor.parse(),
            cursor.parse(),
            cursor.parse(),
            cursor.finish(),
        ) {
            (Ok(x), Ok(y), Ok(z), Ok(())) => point(x, y, z),
            _ => -1,
        };
    }
    // A light callback that still depends on the invoked alias and raw tail.
    let mut result = (literal.encode_utf16().count() as i32)
        .wrapping_mul(31)
        .wrapping_add(args.encode_utf16().count() as i32)
        .wrapping_add(if redirected { 3 } else { 1 });
    if flags {
        let Ok(parsed) = Input::new(args).flags("sehod", "m") else {
            return -1;
        };
        for flag in parsed.flags() {
            result = result.wrapping_mul(33).wrapping_add(flag.name as i32);
        }
        for item in parsed.positionals() {
            result = result
                .wrapping_mul(33)
                .wrapping_add(item.value().len() as i32);
        }
    }
    result
}

fn complete(env: &mut Env<'_>, context: &JObject<'_>, args: &str) -> Result<i32, Error> {
    let start = Input::new(args).completion_start();
    // Brigadier operates in UTF-16 code units. Zero denotes the implicit offset.
    let encoded = i32::try_from(args[..start].encode_utf16().count() + 1).map_err(|_| invalid())?;
    let rows = Auto::new(env.new_string("oak_log[axis=x]\n🪓 wool.schem")?);
    env.call_method(
        context,
        jni_str!("publish"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&rows)],
    )?
    .v()?;
    Ok(encoded)
}

// Bits 0 and 1 select execute, suggestions or redirect. Bit 2 enables the
// framework's flag parser. A slot code of zero is the original literal path.
#[jni_mangle("rustfabric.bench.Commands")]
pub fn dispatch<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass<'a>,
    context: JObject<'a>,
    route: i32,
    literal: JString<'a>,
    args: JString<'a>,
) -> i32 {
    env.with_env(|env| {
        let action = route & 3;
        let slot = usize::try_from(route >> 3).map_err(|_| invalid())?;
        let registry = || {
            COMMANDS
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        let name = (slot == 0)
            .then(|| literal.try_to_string(env))
            .transpose()?;
        let args = args.try_to_string(env)?;
        let command = if let Some(text) = name.as_deref() {
            registry().by_name.get(text).copied()
        } else {
            registry().by_slot.get(slot - 1).copied()
        }
        .ok_or_else(invalid)?;
        match action {
            1 | 3 => Ok((command.invoke)(
                command.literal,
                &args,
                action == 3,
                route & 4 != 0,
            )),
            2 => complete(env, &context, &args),
            _ => Err(invalid()),
        }
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

fn point(x: i32, y: i32, z: i32) -> i32 {
    x.wrapping_mul(31)
        .wrapping_add(y)
        .wrapping_mul(31)
        .wrapping_add(z)
}

#[jni_mangle("rustfabric.bench.Commands")]
pub fn typed(_: EnvUnowned<'_>, _: JClass<'_>, x: i32, y: i32, z: i32) -> i32 {
    point(x, y, z)
}

#[jni_mangle("rustfabric.bench.Commands")]
pub fn append(_: EnvUnowned<'_>, _: JClass<'_>, previous: i32, value: i32) -> i32 {
    previous.wrapping_mul(31).wrapping_add(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_commands_cannot_shift_slots() {
        let mut catalog = Catalog::default();
        for name in ["/replace", "/re", "we", "worldedit"] {
            catalog.insert(name).unwrap();
        }
        assert!(catalog.insert("/replace").is_err());
        catalog.insert("/added").unwrap();
        assert_eq!(catalog.by_slot[0].literal, "/replace");
        assert_eq!(catalog.by_slot[1].literal, "/re");
        assert_eq!(catalog.by_slot[4].literal, "/added");
        assert_eq!(catalog.by_name.keys().next(), Some(&"/added"));
    }

    #[test]
    fn raw_point_callback_accepts_signed_triplets() {
        assert_eq!(handle("/pos1", "-1 80 30", false, false), point(-1, 80, 30));
        assert_eq!(handle("/pos1", "1 2", false, false), -1);
        assert_eq!(handle("/pos1", "1 2 3 4", false, false), -1);
    }
}
