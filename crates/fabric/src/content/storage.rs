//! Common transaction and snapshot transport for Fabric storage families.
//! Live storage, transaction and game handles stay on the Java stack.
use super::{
    ItemKey,
    lookup::{LookupLevel, side_index},
};
use crate::{Result, minecraft::Direction, server::blocks::BlockPos};
use jni::{
    JValue,
    errors::Error,
    jni_sig, jni_str,
    objects::{Auto, JByteArray, JObject},
};

/// Each movement runs inside exactly one Fabric transaction.
#[derive(Debug, Clone, Copy)]
#[repr(i32)]
pub enum Transfer {
    /// Report the amount that could be moved, then abort all changes.
    Simulate = 0,
    /// Commit the actual amount moved, even when less than requested.
    UpTo = 1,
    /// Abort any partial movement and return zero unless the request was met.
    Exact = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub(super) enum Kind {
    Fluid,
    Item,
    Resource,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Address {
    pub(super) position: BlockPos,
    pub(super) side: Option<Direction>,
    pub(super) kind: Kind,
}

pub(super) enum Action {
    Insert,
    Extract,
    Move(Address),
}

impl Address {
    pub(super) fn snapshot<T>(
        self,
        level: &impl LookupLevel,
        channel: Option<&str>,
        make: fn(Option<String>, bool, u64, u64) -> T,
    ) -> Result<Option<Vec<T>>> {
        let p = self.position;
        let face = side_index(self.side)?;
        level.access_level(|java, world| {
            let channel = channel
                .map(|id| java.env.new_string(id))
                .transpose()?
                .map(Auto::new);
            let null = JObject::null();
            let key: &JObject<'_> = match &channel {
                Some(value) => value,
                None => &null,
            };
            let data = java
                .env
                .call_static_method(
                    java.bridge,
                    jni_str!("storageSnapshot"),
                    jni_sig!("(Ljava/lang/Object;IIIIILjava/lang/String;)[B"),
                    &[
                        JValue::Object(world),
                        JValue::Int(p.x),
                        JValue::Int(p.y),
                        JValue::Int(p.z),
                        JValue::Int(face),
                        JValue::Int(self.kind as i32),
                        JValue::Object(key),
                    ],
                )?
                .l()?;
            if data.is_null() {
                return Ok(None);
            }
            let data = Auto::new(java.env.cast_local::<JByteArray>(data)?);
            decode(&java.env.convert_byte_array(&*data)?, make).map(Some)
        })
    }

    pub(super) fn update(
        self,
        level: &impl LookupLevel,
        resource: &str,
        amount: u64,
        policy: Transfer,
        action: Action,
    ) -> Result<Option<u64>> {
        let (operation, target) = match action {
            Action::Insert => (0, self),
            Action::Extract => (1, self),
            Action::Move(to) if to.kind == self.kind && to.position != self.position => (2, to),
            Action::Move(_) => return Err(Error::WrongObjectType),
        };
        let p = self.position;
        let face = side_index(self.side)?;
        let q = target.position;
        let to_face = side_index(target.side)?;
        let amount = i64::try_from(amount).map_err(|_| Error::WrongObjectType)?;
        level.access_level(|java, world| {
            let key = Auto::new(java.env.new_string(resource)?);
            let n = java
                .env
                .call_static_method(
                    java.bridge,
                    jni_str!("storageTransfer"),
                    jni_sig!("(Ljava/lang/Object;IIIIILjava/lang/String;JIIIIII)J"),
                    &[
                        JValue::Object(world),
                        JValue::Int(p.x),
                        JValue::Int(p.y),
                        JValue::Int(p.z),
                        JValue::Int(face),
                        JValue::Int(self.kind as i32),
                        JValue::Object(&key),
                        JValue::Long(amount),
                        JValue::Int(policy as i32),
                        JValue::Int(operation),
                        JValue::Int(q.x),
                        JValue::Int(q.y),
                        JValue::Int(q.z),
                        JValue::Int(to_face),
                    ],
                )?
                .j()?;
            moved(n, amount)
        })
    }
}

pub(super) fn moved(n: i64, amount: i64) -> Result<Option<u64>> {
    match n {
        -1 => Ok(None),
        0.. if n <= amount => Ok(Some(n as u64)),
        _ => Err(Error::WrongObjectType),
    }
}

fn decode<T>(mut input: &[u8], make: fn(Option<String>, bool, u64, u64) -> T) -> Result<Vec<T>> {
    fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
        let (value, rest) = bytes.split_at_checked(n).ok_or(Error::WrongObjectType)?;
        *bytes = rest;
        Ok(value)
    }
    fn quantity(bytes: &mut &[u8]) -> Result<u64> {
        let n = i64::from_be_bytes(take(bytes, 8)?.try_into().unwrap());
        u64::try_from(n).map_err(|_| Error::WrongObjectType)
    }
    if input.len() > 1 << 20 {
        return Err(Error::WrongObjectType);
    }
    let mut result = Vec::new();
    while !input.is_empty() {
        let length = u16::from_be_bytes(take(&mut input, 2)?.try_into().unwrap()) as usize;
        let key = take(&mut input, length)?;
        let has_components = match take(&mut input, 1)?[0] {
            0 => false,
            1 => true,
            _ => return Err(Error::WrongObjectType),
        };
        let amount = quantity(&mut input)?;
        let capacity = quantity(&mut input)?;
        let resource = if key.is_empty() {
            if has_components || amount != 0 {
                return Err(Error::WrongObjectType);
            }
            None
        } else {
            let key = str::from_utf8(key).map_err(|_| Error::WrongObjectType)?;
            ItemKey::parse(key).map_err(|_| Error::WrongObjectType)?;
            Some(key.to_owned())
        };
        result.push(make(resource, has_components, amount, capacity));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn results_distinguish_storage_miss_refusal_and_invalid_amounts() {
        assert_eq!(moved(-1, 10).unwrap(), None);
        assert_eq!(moved(0, 10).unwrap(), Some(0));
        assert_eq!(moved(10, 10).unwrap(), Some(10));
        assert!(moved(-2, 10).is_err());
        assert!(moved(11, 10).is_err());
    }
    #[test]
    fn views_are_independent_and_truncation_is_rejected() {
        use crate::content::fluid::{BUCKET, FluidView};
        let decode = |input: &[u8]| {
            super::decode(input, |fluid, has_components, amount, capacity| FluidView {
                fluid,
                has_components,
                amount,
                capacity,
            })
        };
        let mut data = b"\0\x0fminecraft:water\x01".to_vec();
        data.extend(33_u64.to_be_bytes());
        data.extend(BUCKET.to_be_bytes());
        for end in 1..data.len() {
            assert!(decode(&data[..end]).is_err())
        }
        let pos = data.len();
        data.extend([0; 11]);
        data.extend(55_u64.to_be_bytes());
        let views = decode(&data).unwrap();
        assert_eq!(
            views[0],
            FluidView {
                fluid: Some("minecraft:water".into()),
                has_components: true,
                amount: 33,
                capacity: BUCKET
            }
        );
        assert_eq!(
            views[1],
            FluidView {
                fluid: None,
                has_components: false,
                amount: 0,
                capacity: 55
            }
        );
        data[pos + 10] = 1;
        assert!(decode(&data).is_err());
        data[pos + 10] = 0;
        data[pos + 11] = 0x80;
        assert!(decode(&data).is_err());
    }
}
