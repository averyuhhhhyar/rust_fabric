//! Fabric permission checks may arrive on arbitrary JVM threads. Only copied
//! scalar values and strings enter user code, never contexts, servers or nodes.
//! Each registration uses a shared closure so concurrent or recursive requests
//! cannot block on a listener held by the invoking thread.
use super::{DispatchGuard, Key, List, Registry, add, listeners};
use fabric_runtime::jni::{
    Env,
    errors::{Error, Result},
    objects::{Auto, JObject, JObjectArray, JString},
};
use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock},
};

/// The owner category reported by Fabric.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubjectKind {
    Player,
    Entity,
    System,
    Other,
}

/// The UUID preserves Java's most-significant and least-significant halves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PermissionSubject<'a> {
    pub uuid: u128,
    pub kind: SubjectKind,
    pub name: Option<&'a str>,
    pub vanilla_level: u8,
}

/// The built-in codec, or a custom codec validated by the Java permission node.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PermissionKind {
    Boolean,
    Integer,
    Text,
    Custom,
}

/// Do not assume two nodes sharing an identifier use the same codec.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PermissionKey<'a> {
    pub id: &'a str,
    pub kind: PermissionKind,
}

/// A defined result stops traversal, including an explicit false or zero.
/// The Java node validates the result before returning it to the caller.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PermissionValue {
    Boolean(bool),
    Integer(i32),
    Text(String),
}

type Resolve = Arc<
    dyn Fn(PermissionSubject<'_>, PermissionKey<'_>) -> Result<Option<PermissionValue>>
        + Send
        + Sync,
>;
type Prepare = Arc<dyn Fn(PermissionSubject<'_>) -> Result<Option<String>> + Send + Sync>;
static REQUESTS: Registry<Resolve> = RwLock::new(BTreeMap::new());
static PREPARATIONS: Registry<Prepare> = RwLock::new(BTreeMap::new());

/// Return None to pass to the next listener. Callbacks may run concurrently.
#[derive(Clone, Copy)]
pub struct PermissionChecks(pub(super) Key);
impl PermissionChecks {
    pub fn register(
        self,
        resolve: impl Fn(PermissionSubject<'_>, PermissionKey<'_>) -> Result<Option<PermissionValue>>
        + Send
        + Sync
        + 'static,
    ) {
        add(&REQUESTS, self.0, Arc::new(resolve));
    }
}

/// Contribute an offline name, or None to leave the context untouched.
/// All listeners see the original context. Fabric applies their results later
/// in registration order. Use a prefilled local cache and avoid blocking here.
#[derive(Clone, Copy)]
pub struct OfflinePlayers(pub(super) Key);
impl OfflinePlayers {
    pub fn register(
        self,
        prepare: impl Fn(PermissionSubject<'_>) -> Result<Option<String>> + Send + Sync + 'static,
    ) {
        add(&PREPARATIONS, self.0, Arc::new(prepare));
    }
}

fn resolve<T: Clone>(
    list: &List<T>,
    invoke: impl Fn(&T) -> Result<Option<PermissionValue>>,
) -> Result<Option<PermissionValue>> {
    match list {
        List::Empty => Ok(None),
        List::One(entry) => invoke(entry),
        List::Many(entries) => {
            for entry in entries.iter() {
                if let Some(value) = invoke(entry)? {
                    return Ok(Some(value));
                }
            }
            Ok(None)
        }
    }
}

fn decode<'a>(
    name: Option<&'a str>,
    [hi, lo, flags, _]: [i64; 4],
) -> Result<(PermissionSubject<'a>, PermissionKind)> {
    let kind = match (flags >> 8) & 255 {
        0 => SubjectKind::Player,
        1 => SubjectKind::Entity,
        2 => SubjectKind::System,
        3 => SubjectKind::Other,
        _ => return Err(Error::WrongObjectType),
    };
    let codec = match flags >> 16 {
        0 => PermissionKind::Custom,
        1 => PermissionKind::Boolean,
        2 => PermissionKind::Integer,
        3 => PermissionKind::Text,
        _ => return Err(Error::WrongObjectType),
    };
    let uuid = (u128::from(hi as u64) << 64) | u128::from(lo as u64);
    Ok((
        PermissionSubject {
            uuid,
            kind,
            name,
            vanilla_level: flags as u8,
        },
        codec,
    ))
}

fn text(env: &mut Env<'_>, value: JObject<'_>) -> Result<String> {
    let raw = Auto::new(env.cast_local::<JString>(value)?);
    raw.try_to_string(env)
}

pub(super) fn dispatch<'local>(
    env: &mut Env<'local>,
    id: i32,
    offline: bool,
    [name, node, out, ..]: [JObject<'local>; 6],
    scalars: [i64; 4],
) -> Result<u8> {
    let _guard = DispatchGuard::enter();
    let name = (!name.is_null()).then(|| text(env, name)).transpose()?;
    let (subject, kind) = decode(name.as_deref(), scalars)?;
    if offline {
        let mut names = Vec::new();
        listeners(&PREPARATIONS, id).call(|entry| {
            if let Some(name) = (entry.callback)(subject)? {
                names.push(name);
            }
            Ok(())
        })?;
        let Some(first) = names.first() else {
            return Ok(0);
        };
        let first = Auto::new(env.new_string(first)?);
        let values = Auto::new(JObjectArray::<JString>::new(env, names.len(), &*first)?);
        for (index, name) in names.iter().enumerate().skip(1) {
            let object = Auto::new(env.new_string(name)?);
            values.set_element(env, index, &*object)?;
        }
        let output = Auto::new(env.cast_local::<JObjectArray>(out)?);
        output.set_element(env, 0, &*values)?;
        return Ok(1);
    }
    let key = text(env, node)?;
    let answer = resolve(&listeners(&REQUESTS, id), |entry| {
        (entry.callback)(subject, PermissionKey { id: &key, kind })
    })?;
    let (code, value) = match answer {
        None => return Ok(0),
        Some(PermissionValue::Boolean(value)) => return Ok(if value { 1 } else { 2 }),
        Some(PermissionValue::Integer(number)) => (3, number.to_string()),
        Some(PermissionValue::Text(value)) => (4, value),
    };
    let output = Auto::new(env.cast_local::<JObjectArray>(out)?);
    let value = Auto::new(env.new_string(value)?);
    output.set_element(env, 0, &*value)?;
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn explicit_false_is_a_decision_and_stops_traversal() -> Result<()> {
        let mut list = List::Empty;
        for i in 0..3 {
            list.push(i);
        }
        let observed = Cell::new(0);
        let value = resolve(&list, |i| {
            observed.set(observed.get() + 1);
            Ok((*i != 0).then_some(PermissionValue::Boolean(false)))
        })?;
        assert_eq!(value, Some(PermissionValue::Boolean(false)));
        assert_eq!(observed.get(), 2);
        Ok(())
    }
    #[test]
    fn uuid_halves_and_codes_preserve_sign_bits() -> Result<()> {
        let (subject, kind) = decode(Some("visitor"), [i64::MIN, -1, 0x30204, 0])?;
        assert_eq!(subject.uuid, 0x8000_0000_0000_0000_ffff_ffff_ffff_ffff);
        assert_eq!(subject.vanilla_level, 4);
        assert_eq!(subject.kind, SubjectKind::System);
        assert_eq!(kind, PermissionKind::Text);
        assert!(decode(None, [0, 0, 0x00401, 0]).is_err());
        assert!(decode(None, [0, 0, 0x40000, 0]).is_err());
        Ok(())
    }
}
