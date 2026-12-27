//! Fabric mod protocols advertise versions and, optionally, require a compatible peer.
//! Use a feature ID when several mods can provide the same capability. This does
//! not register a packet codec or authorize a request.
//!
//! ```no_run
//! use fabric::{content::RegistrationError, networking::{ModProtocol, ProtocolId}};
//!
//! fn register() -> Result<(), RegistrationError> {
//!     // Install during common initialization. Players without the feature may join.
//!     let id = ProtocolId::feature("amber/maps")?;
//!     ModProtocol::new(id, "Amber maps", "2.0.0").register()
//! }
//! ```
//!
//! Read the negotiated state from the actual connection. A missing version
//! can mean that this peer did not participate in protocol exchange.
//!
//! ```no_run
//! use fabric::{event::ServerPlayConnectionEvents, networking::{ProtocolId, ProtocolPeer}};
//! let maps = ProtocolId::feature("amber/maps").unwrap();
//! ServerPlayConnectionEvents::JOIN.register(move |listener, _, _| {
//!     if let Some(version) = listener.remote_version(&maps)? {
//!         println!("Peer advertises {version}");
//!     }
//!     Ok(())
//! });
//! ```

mod lookup;
pub use lookup::{ProtocolPeer, RemoteProtocol};

use super::{ItemKey, RegistrationError, batch::Batch};

/// A qualified protocol identifier. Namespace and path are unrelated to the
/// numeric IDs in a world's registries. Retain this Rust value across reloads.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProtocolId(String);

impl ProtocolId {
    pub const MOD: &str = "mod";
    pub const FEATURE: &str = "feature";
    pub const SPECIAL: &str = "special";

    pub fn parse(id: &str) -> Result<Self, RegistrationError> {
        ItemKey::parse(id)?;
        Ok(Self(id.to_owned()))
    }

    fn named(namespace: &str, path: &str) -> Result<Self, RegistrationError> {
        let id = format!("{namespace}:{path}");
        ItemKey::parse(&id)?;
        Ok(Self(id))
    }

    /// The default protocol identifier of a mod.
    pub fn mod_id(id: &str) -> Result<Self, RegistrationError> {
        Self::named(Self::MOD, id)
    }

    pub fn feature(path: &str) -> Result<Self, RegistrationError> {
        Self::named(Self::FEATURE, path)
    }

    pub fn special(path: &str) -> Result<Self, RegistrationError> {
        Self::named(Self::SPECIAL, path)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A registration or a detached copy of a protocol in Fabric's registry.
/// Empty requirements advertise without imposing a version restriction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModProtocol {
    pub id: ProtocolId,
    pub name: String,
    pub version: String,
    pub require_on_client: String,
    pub require_on_server: String,
}

impl ModProtocol {
    pub fn new(id: ProtocolId, name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            version: version.into(),
            require_on_client: String::new(),
            require_on_server: String::new(),
        }
    }

    /// Pass version predicates to Fabric. The server asks joining clients
    /// for `client` and clients ask the server for `server`.
    #[must_use]
    pub fn requirements(mut self, client: impl Into<String>, server: impl Into<String>) -> Self {
        self.require_on_client = client.into();
        self.require_on_server = server.into();
        self
    }

    /// Queue a declaration on the current common initializer thread.
    /// Fabric checks for collisions with other mods during installation.
    pub fn register(self) -> Result<(), RegistrationError> {
        if !fabric_bindings::PROTOCOL_REGISTER {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[protocol.register]__");
        }
        if self.name.trim().is_empty() || self.version.trim().is_empty() {
            return Err(RegistrationError::InvalidProtocol);
        }
        let mut data = Vec::new();
        for text in [
            &self.name,
            &self.version,
            &self.require_on_client,
            &self.require_on_server,
        ] {
            field(&mut data, text)?;
        }
        BATCH.with(|batch| batch.append_declaration(self.id.as_str(), 1, &data))
    }

    /// Show one namespace before another in Fabric's incompatibility message.
    /// Anchor one side to `special`, `mod` or `feature`. Fabric rejects conflicting
    /// order constraints during installation.
    pub fn display_before(first: &str, second: &str) -> Result<(), RegistrationError> {
        if !fabric_bindings::PROTOCOL_ORDER {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[protocol.order]__");
        }
        let anchored = [first, second].iter().any(|&s| {
            matches!(
                s,
                ProtocolId::MOD | ProtocolId::SPECIAL | ProtocolId::FEATURE
            )
        });
        if first == second || !anchored {
            return Err(RegistrationError::InvalidProtocol);
        }
        for namespace in [first, second] {
            ItemKey::parse(&format!("{namespace}:x"))?;
        }
        let mut data = Vec::new();
        field(&mut data, second)?;
        BATCH.with(|batch| batch.append_action(first, 2, &data))
    }
}

fn field(out: &mut Vec<u8>, text: &str) -> Result<(), RegistrationError> {
    let len = u16::try_from(text.len()).map_err(|_| RegistrationError::DescriptorFull)?;
    if out.len() + 2 + text.len() > 65536 {
        return Err(RegistrationError::DescriptorFull);
    }
    out.extend(len.to_be_bytes());
    out.extend(text.as_bytes());
    Ok(())
}

thread_local! {
    static BATCH: Batch = const { Batch::new() };
}

pub(super) fn initialize(id: &'static str, run: impl FnOnce() -> i32) -> i32 {
    Batch::initialize(&BATCH, id, b"RFQ1", run)
}

#[doc(hidden)]
pub fn take(out: &mut [u8]) -> i32 {
    BATCH.with(|batch| batch.take(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use RegistrationError::*;

    #[test]
    fn protocol_ids_and_batches_preserve_optional_and_directional_requirements() {
        let id = ProtocolId::feature("sample/radar").unwrap();
        assert_eq!(id.as_str(), "feature:sample/radar");
        assert_eq!(ProtocolId::mod_id("sample").unwrap().as_str(), "mod:sample");
        assert_eq!(
            ProtocolId::special("demo").unwrap().as_str(),
            "special:demo"
        );
        for bad in ["", "a:b", "x/y:z", "X", "/bad"] {
            assert_eq!(ProtocolId::feature(bad), Err(InvalidKey));
        }
        let radar = ModProtocol::new(id, "Radar ✓", "2");
        assert_eq!(radar.clone().register(), Err(OutsideInitializer));
        assert_eq!(
            initialize("sample", || {
                assert_eq!(
                    ModProtocol::display_before("other", "unknown"),
                    Err(InvalidProtocol)
                );
                assert_eq!(
                    ModProtocol::display_before("mod", "mod"),
                    Err(InvalidProtocol)
                );
                assert_eq!(
                    ModProtocol::display_before("bad!", "feature"),
                    Err(InvalidKey)
                );
                ModProtocol::display_before("sample", "feature").unwrap();
                let mut bad = radar.clone();
                bad.version.clear();
                assert_eq!(bad.register(), Err(InvalidProtocol));
                let mut huge = radar.clone();
                huge.name = "x".repeat(65536);
                assert_eq!(huge.register(), Err(DescriptorFull));
                radar.clone().requirements(">=2", "").register().unwrap();
                assert_eq!(radar.clone().register(), Err(Duplicate));
                std::thread::spawn(move || assert_eq!(radar.register(), Err(OutsideInitializer)))
                    .join()
                    .unwrap();
                0
            }),
            0
        );
        let mut bytes = vec![0u8; 65536];
        assert_eq!(take(&mut bytes[..5]), -1);
        let count = take(&mut bytes);
        assert_eq!(&bytes[..count as usize], b"RFQ1\x00\x06sample\x02\x00\x07feature\x00\x14feature:sample/radar\x01\x00\x09Radar \xe2\x9c\x93\x00\x012\x00\x03>=2\x00\x00");
        assert_eq!(take(&mut bytes), -1);
        assert_eq!(initialize("sample", || -1), -1);
        assert_eq!(take(&mut bytes), -1);
    }
}
