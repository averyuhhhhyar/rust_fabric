//! Handwritten Rust equivalents of individual Fabric declarations. Keep
//! descriptor coverage separate from direct calls and callback factories.
//! A search result describes the Rust contract, including returned copies,
//! fallible lookups and deferred registration.
use super::ApiEntry;

pub struct RustOperation {
    pub module: &'static str,
    pub owner: &'static str,
    pub name: &'static str,
    pub descriptor: &'static str,
    pub is_static: bool,
    pub key: &'static str,
    pub rust: &'static str,
}

impl RustOperation {
    pub(super) fn entry(&self) -> ApiEntry {
        ApiEntry {
            key: self.key.into(),
            rust: self.rust.into(),
            java: format!("{}.{}{}", self.owner, self.name, self.descriptor),
            module: self.module.into(),
            behavior: None,
        }
    }
}

struct Owner(&'static str, &'static str);

impl Owner {
    const fn method(
        &self,
        name: &'static str,
        descriptor: &'static str,
        key: &'static str,
        rust: &'static str,
    ) -> RustOperation {
        RustOperation {
            module: self.0,
            owner: self.1,
            name,
            descriptor,
            is_static: false,
            key,
            rust,
        }
    }

    const fn static_member(
        &self,
        name: &'static str,
        descriptor: &'static str,
        key: &'static str,
        rust: &'static str,
    ) -> RustOperation {
        RustOperation {
            is_static: true,
            ..self.method(name, descriptor, key, rust)
        }
    }
}

const TRI: Owner = Owner("fabric-api-base", "net.fabricmc.fabric.api.util.TriState");
const ACTION: Owner = Owner(
    "fabric-api-base",
    "net.fabricmc.fabric.api.util.EventResult",
);
const MOD: &str = "fabric-mod-protocol-api-v1";
const ID: Owner = Owner(MOD, "net.fabricmc.fabric.api.modprotocol.v1.ModProtocolIds");
const PROTOCOL: Owner = Owner(MOD, "net.fabricmc.fabric.api.modprotocol.v1.ModProtocol");
const REGISTRY: Owner = Owner(
    MOD,
    "net.fabricmc.fabric.api.modprotocol.v1.ModProtocolRegistry",
);
const PEER: Owner = Owner(
    MOD,
    "net.fabricmc.fabric.api.modprotocol.v1.RemoteModVersionLookup",
);
const BLOCKS: Owner = Owner(
    "fabric-api-lookup-api-v1",
    "net.fabricmc.fabric.api.lookup.v1.block.BlockApiLookup",
);
const ENTITIES: Owner = Owner(
    "fabric-api-lookup-api-v1",
    "net.fabricmc.fabric.api.lookup.v1.entity.EntityApiLookup",
);
const TRI_TYPE: &str = "Lnet/fabricmc/fabric/api/util/TriState;";
const RESULT_TYPE: &str = "Lnet/fabricmc/fabric/api/util/EventResult;";
const NAMED_ID: &str = "(Ljava/lang/String;)Lnet/minecraft/resources/Identifier;";
const TEXT: &str = "()Ljava/lang/String;";

/// One entry per Java declaration. A registration is queued and a returned
/// protocol is owned. Neither operation exposes a live handle to the registry.
pub const RUST_OPERATIONS: &[RustOperation] = &[
    BLOCKS.method(
        "registerForBlocks",
        "(Lnet/fabricmc/fabric/api/lookup/v1/block/BlockApiLookup$BlockApiProvider;[Lnet/minecraft/world/level/block/Block;)V",
        "content.block_provider",
        "fabric::content::lookup::BlockLookup::register_for(BlockKey, fn(BlockQuery) -> Option<i32>) -> Result<(), RegistrationError>",
    ),
    BLOCKS.method(
        "registerFallback",
        "(Lnet/fabricmc/fabric/api/lookup/v1/block/BlockApiLookup$BlockApiProvider;)V",
        "content.block_fallback",
        "fabric::content::lookup::BlockLookup::register_fallback_for(BlockKey, fn(BlockQuery) -> Option<i32>) -> Result<(), RegistrationError>",
    ),
    BLOCKS.method(
        "find",
        "(Lnet/minecraft/world/level/Level;Lnet/minecraft/core/BlockPos;Ljava/lang/Object;)Ljava/lang/Object;",
        "content.block_lookup",
        "fabric::content::lookup::BlockLookup::find(&impl LookupLevel, BlockPos, Option<Direction>) -> Result<Option<i32>>",
    ),
    ENTITIES.method(
        "registerForTypes",
        "(Lnet/fabricmc/fabric/api/lookup/v1/entity/EntityApiLookup$EntityApiProvider;[Lnet/minecraft/world/entity/EntityType;)V",
        "content.entity_provider",
        "fabric::content::lookup::EntityLookup::register_for(MobKey, fn(EntityQuery) -> Option<i32>) -> Result<(), RegistrationError>",
    ),
    ENTITIES.method(
        "registerFallback",
        "(Lnet/fabricmc/fabric/api/lookup/v1/entity/EntityApiLookup$EntityApiProvider;)V",
        "content.entity_fallback",
        "fabric::content::lookup::EntityLookup::register_fallback_for(MobKey, fn(EntityQuery) -> Option<i32>) -> Result<(), RegistrationError>",
    ),
    ENTITIES.method(
        "find",
        "(Lnet/minecraft/world/entity/Entity;Ljava/lang/Object;)Ljava/lang/Object;",
        "content.entity_lookup",
        "fabric::content::lookup::EntityLookup::find(&impl AttachmentTarget, Option<Direction>) -> Result<Option<i32>>",
    ),
    TRI.static_member(
        "TRUE",
        TRI_TYPE,
        "decision.true",
        "fabric::event::TriState::True",
    ),
    TRI.static_member(
        "FALSE",
        TRI_TYPE,
        "decision.false",
        "fabric::event::TriState::False",
    ),
    TRI.static_member(
        "DEFAULT",
        TRI_TYPE,
        "decision.default",
        "fabric::event::TriState::Default",
    ),
    TRI.static_member(
        "of",
        "(Z)Lnet/fabricmc/fabric/api/util/TriState;",
        "decision.from_bool",
        "fabric::event::TriState::from(bool)",
    ),
    TRI.static_member(
        "of",
        "(Ljava/lang/Boolean;)Lnet/fabricmc/fabric/api/util/TriState;",
        "decision.from_optional",
        "fabric::event::TriState::from(Option<bool>)",
    ),
    TRI.method(
        "get",
        "()Z",
        "decision.get",
        "fabric::event::TriState::get(self) -> bool",
    ),
    TRI.method(
        "getBoxed",
        "()Ljava/lang/Boolean;",
        "decision.get_boxed",
        "fabric::event::TriState::get_boxed(self) -> Option<bool>",
    ),
    TRI.method(
        "orElse",
        "(Z)Z",
        "decision.fallback",
        "fabric::event::TriState::or_else(self, bool) -> bool",
    ),
    TRI.method(
        "orElseGet",
        "(Ljava/util/function/BooleanSupplier;)Z",
        "decision.lazy",
        "fabric::event::TriState::or_else_get(self, impl FnOnce() -> bool) -> bool",
    ),
    TRI.method(
        "map",
        "(Lnet/fabricmc/fabric/api/util/BooleanFunction;)Ljava/util/Optional;",
        "decision.map",
        "fabric::event::TriState::map(self, impl FnOnce(bool) -> Option<T>) -> Option<T>",
    ),
    TRI.method(
        "orElseThrow",
        "(Ljava/util/function/Supplier;)Z",
        "decision.error",
        "fabric::event::TriState::ok_or_else(self, impl FnOnce() -> E) -> Result<bool, E>",
    ),
    TRI.static_member(
        "fromSystemProperty",
        "(Ljava/lang/String;)Lnet/fabricmc/fabric/api/util/TriState;",
        "decision.property",
        "fabric::event::TriState::from_system_property(&mut Java, &str) -> Result<TriState>",
    ),
    TRI.method(
        "getSerializedName",
        TEXT,
        "decision.name",
        "fabric::event::TriState::serialized_name(self) -> &'static str",
    ),
    ACTION.static_member(
        "PASS",
        RESULT_TYPE,
        "action.pass",
        "fabric::event::EventResult::Pass",
    ),
    ACTION.static_member(
        "ALLOW",
        RESULT_TYPE,
        "action.allow",
        "fabric::event::EventResult::Allow",
    ),
    ACTION.static_member(
        "DENY",
        RESULT_TYPE,
        "action.deny",
        "fabric::event::EventResult::Deny",
    ),
    ACTION.method(
        "allowAction",
        "()Z",
        "action.decide",
        "fabric::event::EventResult::allow_action(self) -> bool",
    ),
    ACTION.method(
        "allowAction",
        "(Z)Z",
        "action.fallback",
        "fabric::event::EventResult::allow_action_or(self, bool) -> bool",
    ),
    ACTION.method(
        "getSerializedName",
        TEXT,
        "action.name",
        "fabric::event::EventResult::serialized_name(self) -> &'static str",
    ),
    ID.static_member(
        "MOD",
        "Ljava/lang/String;",
        "protocol.mod",
        "fabric::networking::ProtocolId::MOD",
    ),
    ID.static_member(
        "FEATURE",
        "Ljava/lang/String;",
        "protocol.feature",
        "fabric::networking::ProtocolId::FEATURE",
    ),
    ID.static_member(
        "SPECIAL",
        "Ljava/lang/String;",
        "protocol.special",
        "fabric::networking::ProtocolId::SPECIAL",
    ),
    ID.static_member(
        "mod",
        NAMED_ID,
        "protocol.mod_id",
        "fabric::networking::ProtocolId::mod_id(&str) -> Result<ProtocolId, RegistrationError>",
    ),
    ID.static_member(
        "feature",
        NAMED_ID,
        "protocol.feature_id",
        "fabric::networking::ProtocolId::feature(&str) -> Result<ProtocolId, RegistrationError>",
    ),
    ID.static_member(
        "special",
        NAMED_ID,
        "protocol.special_id",
        "fabric::networking::ProtocolId::special(&str) -> Result<ProtocolId, RegistrationError>",
    ),
    PROTOCOL.method(
        "id",
        "()Lnet/minecraft/resources/Identifier;",
        "protocol.snapshot.id",
        "fabric::networking::ModProtocol.id: ProtocolId",
    ),
    PROTOCOL.method(
        "name",
        TEXT,
        "protocol.snapshot.name",
        "fabric::networking::ModProtocol.name: String",
    ),
    PROTOCOL.method(
        "version",
        TEXT,
        "protocol.snapshot.version",
        "fabric::networking::ModProtocol.version: String",
    ),
    PROTOCOL.method(
        "requireOnClient",
        TEXT,
        "protocol.snapshot.client",
        "fabric::networking::ModProtocol.require_on_client: String",
    ),
    PROTOCOL.method(
        "requireOnServer",
        TEXT,
        "protocol.snapshot.server",
        "fabric::networking::ModProtocol.require_on_server: String",
    ),
    REGISTRY.static_member(
        "get",
        "(Lnet/minecraft/resources/Identifier;)Lnet/fabricmc/fabric/api/modprotocol/v1/ModProtocol;",
        "protocol.get",
        "fabric::networking::ModProtocol::get(&mut Java, &ProtocolId) -> Result<Option<ModProtocol>>",
    ),
    REGISTRY.static_member(
        "getAll",
        "()Ljava/util/Collection;",
        "protocol.all",
        "fabric::networking::ModProtocol::all(&mut Java) -> Result<Vec<ModProtocol>>",
    ),
    REGISTRY.static_member(
        "addDisplayOrdering",
        "(Ljava/lang/String;Ljava/lang/String;)Z",
        "protocol.order",
        "fabric::networking::ModProtocol::display_before(first, second) -> Result<(), RegistrationError>",
    ),
    REGISTRY.static_member(
        "register",
        concat!(
            "(Lnet/minecraft/resources/Identifier;Ljava/lang/String;Ljava/lang/String;",
            "Ljava/lang/String;Ljava/lang/String;)Lnet/fabricmc/fabric/api/modprotocol/v1/ModProtocol;",
        ),
        "protocol.register",
        "fabric::networking::ModProtocol::register(self) -> Result<(), RegistrationError>",
    ),
    REGISTRY.static_member(
        "register",
        concat!(
            "(Lnet/minecraft/resources/Identifier;Ljava/lang/String;Ljava/lang/String;",
            "Ljava/lang/String;)Lnet/fabricmc/fabric/api/modprotocol/v1/ModProtocol;",
        ),
        "protocol.register.both",
        "fabric::networking::ModProtocol::new(id, name, version).requirements(rule, rule).register()",
    ),
    PEER.static_member(
        "getRemoteMods",
        "(Lnet/fabricmc/fabric/api/networking/v1/context/PacketContextProvider;)Ljava/util/Collection;",
        "protocol.remote",
        "fabric::networking::ProtocolPeer::remote_protocols(&self) -> Result<Vec<RemoteProtocol>>",
    ),
    PEER.static_member(
        "getRemoteVersion",
        concat!(
            "(Lnet/fabricmc/fabric/api/networking/v1/context/PacketContextProvider;",
            "Lnet/minecraft/resources/Identifier;)Ljava/lang/String;",
        ),
        "protocol.version",
        "fabric::networking::ProtocolPeer::remote_version(&self, &ProtocolId) -> Result<Option<String>>",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    #[test]
    fn each_operation_has_one_searchable_declaration() -> anyhow::Result<()> {
        let mut signatures = BTreeSet::new();
        let mut keys = BTreeSet::new();
        for op in RUST_OPERATIONS {
            assert!(keys.insert(op.key), "{}", op.key);
            assert!(
                signatures.insert((op.owner, op.name, op.descriptor)),
                "{}",
                op.key
            );
        }
        for (name, key) in [
            ("Block", "content.block_fallback"),
            ("Entity", "content.entity_fallback"),
        ] {
            let query = crate::lookup(&format!("{name}ApiLookup.registerFallback"))?;
            assert_eq!(query.len(), 1);
            assert_eq!(query[0].key, key);
            assert_eq!(
                crate::lookup(&format!("{name}Lookup::register_fallback_for"))?[0].key,
                key
            );
        }
        let overloaded = crate::lookup("ModProtocolRegistry.register")?;
        assert_eq!(overloaded.len(), 2);
        assert_ne!(overloaded[0].key, overloaded[1].key);
        let method = crate::lookup("TriState.orElseThrow")?;
        assert_eq!(method.len(), 1);
        assert!(method[0].rust.contains("TriState::ok_or_else"));
        Ok(())
    }
}
