//! Snapshot only the protocol fields explicitly requested on this connection.
//! No Java reference is retained, even when the same player reconnects.
use super::{ModProtocol, ProtocolId};
use crate::{FabricError, Result, java::Java};
use jni::{
    JValue, jni_sig, jni_str,
    objects::{Auto, JByteArray, JObject, JString},
};

/// An advertisement for a protocol on the other end of a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteProtocol {
    pub id: ProtocolId,
    pub version: String,
}

mod sealed {
    pub trait Provider {}
}

/// Connection-scoped lookups on Fabric packet context providers. Use a local
/// listener. The connection can legitimately have no remote advertisements.
pub trait ProtocolPeer: sealed::Provider {
    /// Read one advertisement without copying the other protocols.
    fn remote_version(&self, id: &ProtocolId) -> Result<Option<String>>;

    /// Copy all advertisements in one call. No stable order is implied.
    fn remote_protocols(&self) -> Result<Vec<RemoteProtocol>>;
}

macro_rules! peers {
    ($($ty:ident),+) => {$(
        impl sealed::Provider for fabric_bindings::$ty<'_, '_> {}
        impl ProtocolPeer for fabric_bindings::$ty<'_, '_> {
            fn remote_version(&self, id: &ProtocolId) -> Result<Option<String>> {
                self.with_java(|java, obj| version(java, obj.as_ref(), id))
            }
            fn remote_protocols(&self) -> Result<Vec<RemoteProtocol>> {
                self.with_java(|java, obj| remote(java, obj.as_ref()))
            }
        }
    )+};
}

peers!(
    ClientPacketListener,
    ServerGamePacketListenerImpl,
    ClientConfigurationPacketListenerImpl,
    ServerConfigurationPacketListenerImpl,
    ServerLoginPacketListenerImpl,
    LocalPlayer,
    ServerPlayer
);

fn version<'local>(
    java: &mut Java<'_, 'local>,
    peer: &JObject<'local>,
    id: &ProtocolId,
) -> Result<Option<String>> {
    if !fabric_bindings::PROTOCOL_VERSION {
        return fabric_bindings::omitted("__rustfabric_use_v2[protocol.version]__");
    }
    let key = Auto::new(java.env.new_string(id.as_str())?);
    let value = java
        .env
        .call_static_method(
            java.bridge,
            jni_str!("remoteVersion"),
            jni_sig!("(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(peer), JValue::Object(&key)],
        )?
        .l()?;
    if value.is_null() {
        return Ok(None);
    }
    let version = Auto::new(java.env.cast_local::<JString>(value)?);
    version.try_to_string(java.env).map(Some)
}

fn remote<'local>(
    java: &mut Java<'_, 'local>,
    peer: &JObject<'local>,
) -> Result<Vec<RemoteProtocol>> {
    if !fabric_bindings::PROTOCOL_REMOTE {
        return fabric_bindings::omitted("__rustfabric_use_v2[protocol.remote]__");
    }
    let data = java
        .env
        .call_static_method(
            java.bridge,
            jni_str!("remoteProtocols"),
            jni_sig!("(Ljava/lang/Object;)[B"),
            &[JValue::Object(peer)],
        )?
        .l()?;
    let data = Auto::new(java.env.cast_local::<JByteArray>(data)?);
    decode_remote(&java.env.convert_byte_array(&*data)?)
}

impl ModProtocol {
    /// Look up one local registration. Its requirements are included.
    pub fn get(java: &mut Java<'_, '_>, id: &ProtocolId) -> Result<Option<Self>> {
        if !fabric_bindings::PROTOCOL_GET {
            return fabric_bindings::omitted("__rustfabric_use_v2[protocol.get]__");
        }
        let key = Auto::new(java.env.new_string(id.as_str())?);
        let data = java
            .env
            .call_static_method(
                java.bridge,
                jni_str!("localProtocol"),
                jni_sig!("(Ljava/lang/String;)[B"),
                &[JValue::Object(&key)],
            )?
            .l()?;
        if data.is_null() {
            return Ok(None);
        }
        let data = Auto::new(java.env.cast_local::<JByteArray>(data)?);
        let mut values = decode_local(&java.env.convert_byte_array(&*data)?)?;
        if values.len() != 1 || &values[0].id != id {
            return Err(FabricError::WrongObjectType);
        }
        Ok(values.pop())
    }

    /// Copy the local registry on the game thread.
    pub fn all(java: &mut Java<'_, '_>) -> Result<Vec<Self>> {
        if !fabric_bindings::PROTOCOL_ALL {
            return fabric_bindings::omitted("__rustfabric_use_v2[protocol.all]__");
        }
        let data = java
            .env
            .call_static_method(
                java.bridge,
                jni_str!("localProtocols"),
                jni_sig!("()[B"),
                &[],
            )?
            .l()?;
        let data = Auto::new(java.env.cast_local::<JByteArray>(data)?);
        decode_local(&java.env.convert_byte_array(&*data)?)
    }
}

// RFQ2 (local) and RFQ3 (remote) use big-endian u16 UTF-8 byte lengths.
// Frame size, field count and text boundaries are checked before publication.
fn field(input: &mut &[u8]) -> Result<String> {
    let (n, tail) = input
        .split_first_chunk::<2>()
        .ok_or(FabricError::WrongObjectType)?;
    let (value, rest) = tail
        .split_at_checked(u16::from_be_bytes(*n) as usize)
        .ok_or(FabricError::WrongObjectType)?;
    *input = rest;
    std::str::from_utf8(value)
        .map(str::to_owned)
        .map_err(|_| FabricError::WrongObjectType)
}

fn rows<T>(
    data: &[u8],
    magic: &[u8; 4],
    parse: impl Fn(ProtocolId, &mut &[u8]) -> Result<T>,
) -> Result<Vec<T>> {
    if data.len() > 1 << 20 {
        return Err(FabricError::WrongObjectType);
    }
    let mut rest = data
        .strip_prefix(magic)
        .ok_or(FabricError::WrongObjectType)?;
    let mut values = Vec::new();
    while !rest.is_empty() {
        if values.len() == 4096 {
            return Err(FabricError::WrongObjectType);
        }
        let key = field(&mut rest)?;
        super::ItemKey::parse(&key).map_err(|_| FabricError::WrongObjectType)?;
        values.push(parse(ProtocolId(key), &mut rest)?);
    }
    Ok(values)
}

fn decode_local(data: &[u8]) -> Result<Vec<ModProtocol>> {
    rows(data, b"RFQ2", |id, rest| {
        Ok(ModProtocol {
            id,
            name: field(rest)?,
            version: field(rest)?,
            require_on_client: field(rest)?,
            require_on_server: field(rest)?,
        })
    })
}
fn decode_remote(data: &[u8]) -> Result<Vec<RemoteProtocol>> {
    rows(data, b"RFQ3", |id, rest| {
        Ok(RemoteProtocol {
            id,
            version: field(rest)?,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_and_remote_frames_are_distinct_and_bounded() {
        let local = b"RFQ2\x00\x05mod:x\x00\x03\xe2\x98\x83\x00\x011\x00\x00\x00\x01*";
        let remote = b"RFQ3\x00\x05mod:x\x00\x011";
        let id = ProtocolId::mod_id("x").unwrap();
        assert_eq!(
            decode_local(local).unwrap(),
            [ModProtocol::new(id.clone(), "☃", "1").requirements("", "*")]
        );
        assert_eq!(
            decode_remote(remote).unwrap(),
            [RemoteProtocol {
                id,
                version: "1".into()
            }]
        );
        assert!(decode_remote(local).is_err() && decode_local(remote).is_err());
        assert_eq!(decode_remote(b"RFQ3").unwrap(), []);
        for end in 5..local.len() {
            assert!(decode_local(&local[..end]).is_err());
        }
        assert!(decode_remote(b"RFQ3\x00\x01x\x00\x00").is_err());
        assert!(decode_remote(b"RFQ3\x00\x03a:b\x00\x01\xff").is_err());
        let mut data = b"RFQ3".to_vec();
        data.extend(remote[4..].repeat(4096));
        assert_eq!(decode_remote(&data).unwrap().len(), 4096);
        data.extend(&remote[4..]);
        assert!(decode_remote(&data).is_err());
        data.resize((1 << 20) + 1, 0);
        assert!(decode_remote(&data).is_err());
    }
}
