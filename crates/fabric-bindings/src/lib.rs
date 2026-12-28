//! Typed Minecraft object views, valid only during the receiving event.
#![deny(unsafe_code)]
// A package deliberately compiles a subset of the shared object machinery.
#![cfg_attr(rf_facade, allow(dead_code, unused_imports, unused_macros))]
use jni::{
    Env,
    errors::Result,
    objects::{Auto, JClass, JObject},
    refs::{LoaderContext, Reference},
};
use std::cell::{Ref, RefCell, RefMut};

/// Opt-in, stateless computations for the pinned, unmodified game.
/// Use the Java API for class initialization or runtime-transformed behavior.
#[allow(
    unused_variables,
    unused_mut,
    unused_assignments,
    clippy::too_many_arguments
)]
pub mod statics {
    /// Errors correspond to Java arithmetic and bounds checks. Direct Cargo
    /// builds only provide signatures. Use cargo fabric test for native bodies.
    #[derive(Debug, PartialEq, Eq, Clone, Copy)]
    pub enum StaticError {
        DivisionByZero,
        InvalidBounds,
        Unlinked(&'static str),
    }
    impl std::fmt::Display for StaticError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::DivisionByZero => f.write_str("integer division by zero"),
                Self::InvalidBounds => f.write_str("invalid argument bounds"),
                Self::Unlinked(key) => write!(
                    f,
                    "run cargo fabric build or cargo fabric test to link {key}"
                ),
            }
        }
    }
    impl std::error::Error for StaticError {}
    impl From<StaticError> for jni::errors::Error {
        fn from(value: StaticError) -> Self {
            Self::ParseFailed(value.to_string())
        }
    }
    #[cold]
    #[inline(never)]
    #[allow(dead_code)]
    fn unlinked<T>(name: &'static str) -> Result<T, StaticError> {
        std::hint::black_box(Err(StaticError::Unlinked(name)))
    }
    include!(env!("RF_STATICS"));
}

/// Typed Java interop is confined to the native callback that owns the frame.
pub mod java {
    /// Use `java.env.cast_local::<JByteArray>(object)` for a byte array returned
    /// by a typed JVM method. Copy its bytes before leaving the callback.
    pub use jni::objects::JByteArray;
    /// Borrow a Java double array inside a callback with `java.env.cast_local::<JDoubleArray>(object)`.
    pub use jni::objects::JDoubleArray;
    /// Borrow a Java int array inside a callback with `java.env.cast_local::<JIntArray>(object)`.
    pub use jni::objects::JIntArray;
    pub use jni::objects::{JObject, JString};

    /// Build a local Java string without normalizing unpaired UTF-16 surrogates.
    ///
    /// Use `String` for normal text. For callbacks that must preserve Java code
    /// units, declare a `JString<'local>` argument or return value. It stays on
    /// the callback thread and expires with that JNI frame, just like `JObject`.
    pub fn string_from_utf16<'local>(
        env: &mut jni::Env<'local>,
        units: &[u16],
    ) -> jni::errors::Result<JString<'local>> {
        use jni::{
            JValue, jni_sig, jni_str,
            objects::{Auto, JCharArray},
        };

        let chars = Auto::new(JCharArray::new(env, units.len())?);
        chars.set_region(env, 0, units)?;
        let string = env.new_object(
            jni_str!("java/lang/String"),
            jni_sig!("([C)V"),
            &[JValue::Object(&chars)],
        )?;
        env.cast_local::<JString>(string)
    }

    /// Passed to generated method and field bindings. Never send it to a worker.
    pub struct Java<'a, 'local> {
        pub env: &'a mut jni::Env<'local>,
        #[doc(hidden)]
        pub bridge: &'a jni::objects::JClass<'local>,
    }
}

#[doc(hidden)]
pub const fn retains_reflection(id: &str) -> bool {
    if FULL {
        return true;
    }
    let bytes = SELECTION;
    let id = id.as_bytes();
    let mut i = 0;
    while i + id.len() <= bytes.len() {
        let mut n = 0;
        while n < id.len() && bytes[i + n] == id[n] {
            n += 1;
        }
        if n == id.len() {
            return true;
        }
        i += 1;
    }
    false
}

#[doc(hidden)]
pub const COMMANDS: bool = cfg!(rf_commands) || FULL;
#[doc(hidden)]
pub const CLIENT_PLAY: bool = cfg!(rf_client_play);
#[doc(hidden)]
pub const SERVER_PLAY: bool = cfg!(rf_server_play);

#[doc(hidden)]
pub const SERVER_CHAT: bool = cfg!(rf_server_chat) || FULL;
#[doc(hidden)]
pub const SERVER_PERMISSIONS: bool = cfg!(rf_server_permissions) || FULL;
#[doc(hidden)]
pub const SERVER_PLAYER_CONTEXT: bool = cfg!(rf_server_player_context) || FULL;
#[doc(hidden)]
pub const SERVER_LEVELS: bool = cfg!(rf_server_levels) || FULL;
#[doc(hidden)]
pub const SERVER_WITH_LEVEL: bool = cfg!(rf_server_with_level) || FULL;
#[doc(hidden)]
pub const SERVER_LEVEL_JAVA: bool = cfg!(rf_server_level_java) || FULL;
#[doc(hidden)]
pub const SERVER_SOURCE_JAVA: bool = cfg!(rf_server_source_java) || FULL;
#[doc(hidden)]
pub const SERVER_COMMAND_JAVA: bool = cfg!(rf_server_command_java) || FULL;
#[doc(hidden)]
pub const SERVER_PLAYER_NAME: bool = cfg!(rf_server_player_name) || FULL;
#[doc(hidden)]
pub const SERVER_ONLINE_PLAYER: bool = cfg!(rf_server_online_player) || FULL;
#[doc(hidden)]
pub const SERVER_ITEM_NAME: bool = cfg!(rf_server_item_name) || FULL;
#[doc(hidden)]
pub const SERVER_FLIGHT: bool = cfg!(rf_server_flight) || FULL;
#[doc(hidden)]
pub const SERVER_GAME_TIME: bool = cfg!(rf_server_game_time) || FULL;
#[doc(hidden)]
pub const SERVER_HELD_NAME: bool = cfg!(rf_server_held_name) || FULL;
#[doc(hidden)]
pub const SERVER_HELD_FILTERS: bool = cfg!(rf_server_held_filters);
#[doc(hidden)]
pub const SERVER_HELD_ITEM: bool = cfg!(rf_server_held_item) || FULL;
#[doc(hidden)]
pub const SERVER_GIVE_ITEM: bool = cfg!(rf_server_give_item) || FULL;
#[doc(hidden)]
pub const SERVER_CONFIG_DIR: bool = cfg!(rf_server_config_dir) || FULL;
#[doc(hidden)]
pub const SERVER_BLOCK_PROPERTIES: bool = cfg!(rf_server_block_properties) || FULL;
#[doc(hidden)]
pub const SERVER_BIOMES: bool = cfg!(rf_server_biomes) || FULL;
#[doc(hidden)]
pub const SERVER_SNAPSHOT_BIOMES: bool = cfg!(rf_server_snapshot_biomes) || FULL;
#[doc(hidden)]
pub const SERVER_APPLY_BIOMES: bool = cfg!(rf_server_apply_biomes) || FULL;
#[doc(hidden)]
pub const SERVER_BLOCKS: bool = cfg!(rf_server_blocks) || FULL;
#[doc(hidden)]
pub const SERVER_BLOCK_UPDATES: bool = cfg!(rf_server_block_updates) || FULL;
#[doc(hidden)]
pub const SERVER_ENTITIES: bool = cfg!(rf_server_entities) || FULL;
#[doc(hidden)]
pub const SERVER_DESTROY_BLOCKS: bool = cfg!(rf_server_destroy_blocks) || FULL;
#[doc(hidden)]
pub const SERVER_SNAPSHOT_POINTS_WITH_ENTITIES: bool =
    cfg!(rf_server_snapshot_points_with_entities) || FULL;
#[doc(hidden)]
pub const SERVER_SNAPSHOT: bool = cfg!(rf_server_snapshot) || FULL;
#[doc(hidden)]
pub const SERVER_APPLY: bool = cfg!(rf_server_apply) || FULL;
#[doc(hidden)]
pub const SERVER_SNAPSHOT_INTO: bool = cfg!(rf_server_snapshot_into) || FULL;
#[doc(hidden)]
pub const SERVER_SNAPSHOT_POINTS_INTO: bool = cfg!(rf_server_snapshot_points_into) || FULL;
#[doc(hidden)]
pub const SERVER_APPLY_INTO: bool = cfg!(rf_server_apply_into) || FULL;

#[doc(hidden)]
pub const CONTENT_MOB_RENDER: bool = cfg!(rf_content_mob_render);
#[doc(hidden)]
pub const CONTENT_MOB_ANIMATION: bool = cfg!(rf_content_mob_animation);
#[doc(hidden)]
pub const CONTENT_MOB_LAYERS: bool = cfg!(rf_content_mob_layers);
#[doc(hidden)]
pub const CONTENT_MOB_SPAWN: bool = cfg!(rf_content_mob_spawn);

#[doc(hidden)]
pub const CONTENT_MOBS: bool = cfg!(rf_content_mobs);
#[doc(hidden)]
pub const CONTENT_ATTRIBUTE_BASE: bool = cfg!(rf_content_attribute_base);
#[doc(hidden)]
pub const CONTENT_ATTRIBUTE_ADD: bool = cfg!(rf_content_attribute_add);
#[doc(hidden)]
pub const CONTENT_ATTRIBUTE_REMOVE: bool = cfg!(rf_content_attribute_remove);
#[doc(hidden)]
pub const CONTENT_MOB_ATTRIBUTES: bool = cfg!(rf_content_mob_attributes);
#[doc(hidden)]
pub const CONTENT_MOB_PREDICATE: bool = cfg!(rf_content_mob_predicate);

#[cfg(rf_content_mob_predicate)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_mob_predicate {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_mob_predicate))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_mob_predicate {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_MOB_GOALS: bool = cfg!(rf_content_mob_goals);

#[cfg(rf_content_mob_goals)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_mob_goals {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_mob_goals))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_mob_goals {
    ($($body:tt)*) => {};
}

#[cfg(rf_content_mobs)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_mobs {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_mobs))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_mobs {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_SPAWN_EGG: bool = cfg!(rf_content_spawn_egg);

#[doc(hidden)]
pub const CONTENT_FLUID_FILL: bool = cfg!(rf_content_fluid_fill);
#[doc(hidden)]
pub const CONTENT_FLUID_DRAIN: bool = cfg!(rf_content_fluid_drain);

#[doc(hidden)]
pub const CONTENT_INVENTORY_READ: bool = cfg!(rf_content_inventory_read);
#[doc(hidden)]
pub const CONTENT_INVENTORY_INSERT: bool = cfg!(rf_content_inventory_insert);
#[doc(hidden)]
pub const CONTENT_INVENTORY_EXTRACT: bool = cfg!(rf_content_inventory_extract);
#[doc(hidden)]
pub const CONTENT_INVENTORY_MOVE: bool = cfg!(rf_content_inventory_move);
#[doc(hidden)]
pub const CONTENT_FLUID_MOVE: bool = cfg!(rf_content_fluid_move);

#[doc(hidden)]
pub const CONTENT_RESOURCE_READ: bool = cfg!(rf_content_resource_read);
#[doc(hidden)]
pub const CONTENT_ITEM_STORE: bool = cfg!(rf_content_item_store);
#[doc(hidden)]
pub const CONTENT_RESOURCE_TANK: bool = cfg!(rf_content_resource_tank);
#[doc(hidden)]
pub const CONTENT_RESOURCE_INSERT: bool = cfg!(rf_content_resource_insert);
#[doc(hidden)]
pub const CONTENT_RESOURCE_EXTRACT: bool = cfg!(rf_content_resource_extract);
#[doc(hidden)]
pub const CONTENT_RESOURCE_MOVE: bool = cfg!(rf_content_resource_move);
#[doc(hidden)]
pub const CONTENT_FLUID_READ: bool = cfg!(rf_content_fluid_read);
#[doc(hidden)]
pub const CONTENT_FLUID_TANK: bool = cfg!(rf_content_fluid_tank);
#[doc(hidden)]
pub const CONTENT_FLUID_INSERT: bool = cfg!(rf_content_fluid_insert);
#[doc(hidden)]
pub const CONTENT_FLUID_EXTRACT: bool = cfg!(rf_content_fluid_extract);

#[doc(hidden)]
pub const CONTENT_CUSTOM_FLUIDS: bool = cfg!(rf_content_custom_fluids);
#[cfg(rf_content_custom_fluids)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_custom_fluids {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_custom_fluids))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_custom_fluids {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_ITEM_FLUIDS: bool = cfg!(rf_content_item_fluids);
#[cfg(rf_content_item_fluids)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_item_fluids {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_item_fluids))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_item_fluids {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_PROVIDERS: bool = cfg!(rf_content_providers);
#[doc(hidden)]
pub const CONTENT_BLOCK_LOOKUP: bool = cfg!(rf_content_block_lookup);
#[doc(hidden)]
pub const CONTENT_ENTITY_LOOKUP: bool = cfg!(rf_content_entity_lookup);
#[doc(hidden)]
pub const CONTENT_BLOCK_PROVIDER: bool = cfg!(rf_content_block_provider);
#[doc(hidden)]
pub const CONTENT_ENTITY_PROVIDER: bool = cfg!(rf_content_entity_provider);
#[doc(hidden)]
pub const CONTENT_BLOCK_FALLBACK: bool = cfg!(rf_content_block_fallback);
#[doc(hidden)]
pub const CONTENT_ENTITY_FALLBACK: bool = cfg!(rf_content_entity_fallback);

#[cfg(rf_content_providers)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_providers {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_providers))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_providers {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_ATTACHMENT_OBSERVE: bool = cfg!(rf_content_attachment_observe);

#[cfg(rf_content_attachment_observe)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_attachment_observe {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_attachment_observe))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_attachment_observe {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_COMPONENTS: bool = cfg!(rf_content_components);
#[doc(hidden)]
pub const CONTENT_COMPONENT_READ: bool = cfg!(rf_content_component_read);
#[doc(hidden)]
pub const CONTENT_COMPONENT_DEFAULT: bool = cfg!(rf_content_component_default);
#[doc(hidden)]
pub const CONTENT_COMPONENT_WRITE: bool = cfg!(rf_content_component_write);

#[cfg(rf_content_components)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_components {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_components))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_components {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_BIOME_ORES: bool = cfg!(rf_content_biome_ores);
#[doc(hidden)]
pub const CONTENT_HAS_PLACEMENT: bool = cfg!(rf_content_has_placement);
#[doc(hidden)]
pub const CONTENT_VALID_STRUCTURE: bool = cfg!(rf_content_valid_structure);
#[doc(hidden)]
pub const CONTENT_BIOME_SPAWNS: bool = cfg!(rf_content_biome_spawns);
#[doc(hidden)]
pub const CONTENT_CLIMATE: bool = cfg!(rf_content_climate);
#[doc(hidden)]
pub const CONTENT_VEGETATION: bool = cfg!(rf_content_vegetation);
#[doc(hidden)]
pub const CONTENT_BIOME_FEATURES: bool = cfg!(rf_content_biome_features);

#[cfg(rf_content_biome_features)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_biome_features {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_biome_features))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_biome_features {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_ATTACHMENTS: bool = cfg!(rf_content_attachments);
#[doc(hidden)]
pub const CONTENT_ATTACHMENT_READ: bool = cfg!(rf_content_attachment_read);
#[doc(hidden)]
pub const CONTENT_ATTACHMENT_WRITE: bool = cfg!(rf_content_attachment_write);

#[cfg(rf_content_attachments)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_attachments {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_attachments))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_attachments {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_REGISTRY_SYNC: bool = cfg!(rf_content_registry_sync);
#[doc(hidden)]
pub const SYNC_ADD_ITEM: bool = cfg!(rf_content_sync_add_item);
#[doc(hidden)]
pub const SYNC_ADD_BLOCK: bool = cfg!(rf_content_sync_add_block);
#[doc(hidden)]
pub const SYNC_ADD_FLUID: bool = cfg!(rf_content_sync_add_fluid);
#[doc(hidden)]
pub const SYNC_ADD_ENTITY_TYPE: bool = cfg!(rf_content_sync_add_entity_type);
#[doc(hidden)]
pub const SYNC_REMAP_ITEM: bool = cfg!(rf_content_sync_remap_item);
#[doc(hidden)]
pub const SYNC_REMAP_BLOCK: bool = cfg!(rf_content_sync_remap_block);
#[doc(hidden)]
pub const SYNC_REMAP_FLUID: bool = cfg!(rf_content_sync_remap_fluid);
#[doc(hidden)]
pub const SYNC_REMAP_ENTITY_TYPE: bool = cfg!(rf_content_sync_remap_entity_type);
#[cfg(rf_content_registry_sync)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_registry_sync {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_registry_sync))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_registry_sync {
    ($($body:tt)*) => {};
}
#[cfg(rf_content_sync_add)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_sync_add {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_sync_add))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_sync_add {
    ($($body:tt)*) => {};
}
#[cfg(rf_content_sync_remap)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_sync_remap {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_sync_remap))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_sync_remap {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const TAG_ITEM: bool = cfg!(rf_content_tag_item);
#[doc(hidden)]
pub const TAG_BLOCK: bool = cfg!(rf_content_tag_block);
#[doc(hidden)]
pub const TAG_FLUID: bool = cfg!(rf_content_tag_fluid);
#[doc(hidden)]
pub const TAG_ENTITY_TYPE: bool = cfg!(rf_content_tag_entity_type);
#[doc(hidden)]
pub const TAG_BIOME: bool = cfg!(rf_content_tag_biome);
#[doc(hidden)]
pub const TAG_ENCHANTMENT: bool = cfg!(rf_content_tag_enchantment);
#[doc(hidden)]
pub const TAG_POTION: bool = cfg!(rf_content_tag_potion);
#[doc(hidden)]
pub const TAG_STRUCTURE: bool = cfg!(rf_content_tag_structure);
#[doc(hidden)]
pub const PROTOCOL_INSTALL: bool = cfg!(rf_protocol_install);
#[doc(hidden)]
pub const PROTOCOL_REGISTER: bool = cfg!(rf_protocol_register);
#[doc(hidden)]
pub const PROTOCOL_ORDER: bool = cfg!(rf_protocol_order);
#[doc(hidden)]
pub const PROTOCOL_VERSION: bool = cfg!(rf_protocol_version);
#[doc(hidden)]
pub const PROTOCOL_REMOTE: bool = cfg!(rf_protocol_remote);
#[doc(hidden)]
pub const PROTOCOL_GET: bool = cfg!(rf_protocol_get);
#[doc(hidden)]
pub const PROTOCOL_ALL: bool = cfg!(rf_protocol_all);

#[cfg(rf_protocol_install)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_protocol_install {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_protocol_install))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_protocol_install {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_SERVER_DATA: bool = cfg!(rf_content_server_data);
#[doc(hidden)]
pub const CONTENT_RULES: bool = cfg!(rf_content_rules);
#[doc(hidden)]
pub const CONTENT_RULE_READ: bool = cfg!(rf_content_rule_read);
#[doc(hidden)]
pub const CONTENT_RULE_WRITE: bool = cfg!(rf_content_rule_write);
#[doc(hidden)]
pub const CONTENT_RULE_CHANGE: bool = cfg!(rf_content_rule_change);
#[cfg(rf_content_rules)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_rules {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_rules))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_rules {
    ($($body:tt)*) => {};
}
#[cfg(rf_content_rule_change)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_rule_change {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_rule_change))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_rule_change {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_MENUS: bool = cfg!(rf_content_menus);

#[cfg(rf_content_menus)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_menus {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_menus))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_menus {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_MENU_OPEN: bool = cfg!(rf_content_menu_open);
#[doc(hidden)]
pub const CONTENT_MENU_PAYLOAD: bool = cfg!(rf_content_menu_payload);
#[doc(hidden)]
pub use registry::menu_slot;

#[doc(hidden)]
pub const CONTENT_BLOCKS: bool = cfg!(rf_content_blocks);

#[cfg(rf_content_blocks)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_blocks {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_blocks))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_blocks {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_BLOCK_ITEM: bool = cfg!(rf_content_block_item);

#[doc(hidden)]
pub const CONTENT_BUILTIN_PACKS: bool = cfg!(rf_content_builtin_packs);

#[doc(hidden)]
pub const CONTENT_DATAGEN: bool = cfg!(rf_content_datagen);

// The discovery binary keeps just the feature edge. Only selected code emits
// the payload, so dead declarations and data-only mods require no Java glue.
#[cfg(not(rf_content_data))]
#[doc(hidden)]
#[macro_export]
macro_rules! package_data {
    ($record:literal) => {{
        let _ = $crate::omitted::<()>("__rustfabric_use_v2[content.data]__");
    }};
}

#[cfg(rf_content_data)]
#[doc(hidden)]
#[macro_export]
macro_rules! package_data {
    ($record:literal) => {{
        ::core::hint::black_box($record);
    }};
}

#[doc(hidden)]
pub const CONTENT_ITEMS: bool = cfg!(rf_content_items);

#[cfg(rf_content_items)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_items {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_items))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_items {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_RENDER_DATA: bool = cfg!(rf_content_render_data);

#[doc(hidden)]
pub const CONTENT_RENDER_READ: bool = cfg!(rf_content_render_read);

#[doc(hidden)]
pub const CONTENT_BIOME_READ: bool = cfg!(rf_content_biome_read);

#[doc(hidden)]
pub const CONTENT_BLOCK_ENTITY: bool = cfg!(rf_content_block_entity);

#[doc(hidden)]
pub const CONTENT_BLOCK_SWITCH: bool = cfg!(rf_content_block_switch);

#[cfg(rf_content_block_switch)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_block_switch {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_block_switch))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_block_switch {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_BLOCK_TICK: bool = cfg!(rf_content_block_tick);

#[cfg(rf_content_block_tick)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_block_tick {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_block_tick))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_block_tick {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_BLOCK_USE: bool = cfg!(rf_content_block_use);

#[cfg(rf_content_block_use)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_block_use {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_block_use))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_block_use {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_FOOD: bool = cfg!(rf_content_food);
#[doc(hidden)]
pub const CONTENT_ITEM_USE: bool = cfg!(rf_content_item_use);

#[cfg(rf_content_item_use)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_item_use {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_item_use))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_item_use {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CONTENT_CREATIVE: bool = cfg!(rf_content_creative);
#[doc(hidden)]
pub const CONTENT_REGISTRY_TABLES: bool = cfg!(rf_content_registry_tables);
#[doc(hidden)]
pub const CONTENT_WEATHERING: bool = cfg!(rf_content_weathering);
#[doc(hidden)]
pub const CONTENT_HERO_GIFT: bool = cfg!(rf_content_hero_gift);
#[doc(hidden)]
pub const CONTENT_GAME_EVENT: bool = cfg!(rf_content_game_event);
#[doc(hidden)]
pub const CONTENT_FIRE_READ: bool = cfg!(rf_content_fire_read);
#[doc(hidden)]
pub const CONTENT_PATH_READ: bool = cfg!(rf_content_path_read);
#[doc(hidden)]
pub const CONTENT_STATIC_PATH: bool = cfg!(rf_content_static_path);
#[doc(hidden)]
pub const CONTENT_COPPER_COLLECTION: bool = cfg!(rf_content_copper_collection);
#[doc(hidden)]
pub const CONTENT_GAME_EVENT_EMIT: bool = cfg!(rf_content_game_event_emit);
#[doc(hidden)]
pub const CONTENT_FIRE_BLOCK: bool = cfg!(rf_content_fire_block);
#[doc(hidden)]
pub const CONTENT_FLAME_BLOCK: bool = cfg!(rf_content_flame_block);
#[doc(hidden)]
pub const CONTENT_FLAME_TAG: bool = cfg!(rf_content_flame_tag);
#[doc(hidden)]
pub const CLIENT_SOUND: bool = cfg!(rf_client_sound);
#[doc(hidden)]
pub const CONTENT_SOUND: bool = cfg!(rf_content_sound);
#[doc(hidden)]
pub const CONTENT_FIRE_TAG: bool = cfg!(rf_content_fire_tag);
#[doc(hidden)]
pub const CONTENT_FIRE_ODDS: bool = cfg!(rf_content_fire_odds);
#[doc(hidden)]
pub const CONTENT_DYNAMIC_PATH: bool = cfg!(rf_content_dynamic_path);
#[doc(hidden)]
pub const CONTENT_LAND_PATH: bool = cfg!(rf_content_land_path);
#[doc(hidden)]
pub const CONTENT_OXIDATION: bool = cfg!(rf_content_oxidation);
#[doc(hidden)]
pub const CONTENT_WAXING: bool = cfg!(rf_content_waxing);
#[doc(hidden)]
pub const CONTENT_FARMER_COMPOST: bool = cfg!(rf_content_farmer_compost);
#[cfg(rf_content_dynamic_path)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_dynamic_path {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_dynamic_path))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_dynamic_path {
    ($($body:tt)*) => {};
}
#[cfg(rf_content_registry_tables)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_registry_tables {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_registry_tables))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_registry_tables {
    ($($body:tt)*) => {};
}
#[doc(hidden)]
pub const CONTENT_CREATIVE_TABS: bool = cfg!(rf_content_creative_tabs);
#[doc(hidden)]
pub const CONTENT_TAB_CREATE: bool = cfg!(rf_content_tab_create);
#[doc(hidden)]
pub const CONTENT_TAB_EDIT: bool = cfg!(rf_content_tab_edit);
#[cfg(rf_content_creative_tabs)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_creative_tabs {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_content_creative_tabs))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_content_creative_tabs {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CLIENT_KEY_CLICK: bool = cfg!(rf_client_key_click);

#[doc(hidden)]
pub const CLIENT_KEYS: bool = cfg!(rf_client_keys);

#[cfg(rf_client_keys)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_client_keys {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_client_keys))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_client_keys {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CLIENT_OPTIONS: bool = cfg!(rf_client_options) || !cfg!(rf_subset);

#[cfg(rf_client_options)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_client_options {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_client_options))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_client_options {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CLIENT_STARTUP: bool = cfg!(rf_client_startup) || !cfg!(rf_subset);

#[cfg(rf_client_startup)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_client_startup {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_client_startup))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_client_startup {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const CLIENT_LIGHT: bool = cfg!(rf_client_light) || !cfg!(rf_subset);
#[doc(hidden)]
pub const CLIENT_LEAF_COVERAGE: bool = cfg!(rf_client_leaf_coverage) || !cfg!(rf_subset);
#[doc(hidden)]
pub const CLIENT_NEIGHBORHOOD: bool = cfg!(rf_client_neighborhood) || !cfg!(rf_subset);
#[doc(hidden)]
pub const CLIENT_SECTIONS: bool = cfg!(rf_client_sections) || !cfg!(rf_subset);

#[cfg(rf_client_sections)]
#[doc(hidden)]
#[macro_export]
macro_rules! if_client_sections {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(not(rf_client_sections))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_client_sections {
    ($($body:tt)*) => {};
}

#[doc(hidden)]
pub const VULKAN_FRAME: bool = cfg!(rf_frame) || !cfg!(rf_subset);
#[doc(hidden)]
pub const RAY_QUERY: bool = cfg!(rf_ray_query) || !cfg!(rf_subset);
#[doc(hidden)]
pub const WORLD: bool = cfg!(rf_world) || !cfg!(rf_subset);
#[doc(hidden)]
pub const PREPARE: bool = cfg!(rf_prepare) || !cfg!(rf_subset);

#[cfg(any(rf_vulkan, not(rf_subset)))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_vulkan {
    ($($body:tt)*) => { $($body)* };
}
#[cfg(all(not(rf_vulkan), rf_subset))]
#[doc(hidden)]
#[macro_export]
macro_rules! if_vulkan {
    ($($body:tt)*) => {};
}

mod registry;
pub use registry::{
    BlockId, InventorySnapshot, ItemId, Registry, StackSnapshot, cached_blocks, cached_items,
    command_blocks, command_items,
};

#[cfg(feature = "parallel")]
#[doc(hidden)]
pub mod threaded;

#[cfg(not(feature = "mc-26-4-1"))]
compile_error!("enable exactly one Minecraft version feature, e.g. mc-26-4-1");

/// A thread-confined, local reference. Children share the callback's
/// environment and can outlive their parent, but never the callback itself.
pub struct View<'frame, 'local, T: Into<JObject<'local>>> {
    inner: Backing<'frame, 'local, T>,
}
#[doc(hidden)]
pub struct Context<'frame, 'local> {
    env: RefCell<&'frame mut Env<'local>>,
    bridge: JClass<'local>,
    off_owner: bool,
}

impl<'frame, 'local> Context<'frame, 'local> {
    pub fn new(env: &'frame mut Env<'local>, bridge: JClass<'local>, off_owner: bool) -> Self {
        Self {
            env: RefCell::new(env),
            bridge,
            off_owner,
        }
    }

    // Views from one event share a JNI environment. A callback using
    // with_java or with_player can still capture a sibling view, but must
    // finish its exclusive borrow before that view can make another call.
    fn env(&self) -> Result<Ref<'_, &'frame mut Env<'local>>> {
        self.env
            .try_borrow()
            .map_err(|_| jni::errors::Error::TryLock)
    }

    fn env_mut(&self) -> Result<RefMut<'_, &'frame mut Env<'local>>> {
        self.env
            .try_borrow_mut()
            .map_err(|_| jni::errors::Error::TryLock)
    }
}

type Frame<'frame, 'local> = &'frame Context<'frame, 'local>;
enum Backing<'frame, 'local, T: Into<JObject<'local>>> {
    Live(Frame<'frame, 'local>, Auto<'local, T>),
    #[cfg(feature = "parallel")]
    Shared(threaded::Proxy<'frame>),
}
impl<'frame, 'local, T: Into<JObject<'local>>> View<'frame, 'local, T> {
    #[doc(hidden)]
    pub fn new(env: Frame<'frame, 'local>, raw: T) -> Self {
        Self {
            inner: Backing::Live(env, Auto::new(raw)),
        }
    }
    /// Access Java on the original callback thread. A worker proxy returns
    /// an error, so use register_local for reflection on live views.
    /// Raw access is disabled during off-owner network and resource preparation callbacks.
    /// Read other views first. While the closure holds the environment,
    /// another access to the same event frame returns `Error::TryLock`.
    pub fn with_java<R>(
        &self,
        run: impl FnOnce(&mut java::Java<'_, 'local>, &T) -> Result<R>,
    ) -> Result<R> {
        let (frame, object) = self.local()?;
        let mut env = frame.env_mut()?;
        run(
            &mut java::Java {
                env: &mut env,
                bridge: &frame.bridge,
            },
            object,
        )
    }

    /// Borrow two local arguments under one exclusive JNI borrow. Reject
    /// worker proxies, off-owner calls and views from nested callback frames.
    #[doc(hidden)]
    pub fn with_java_peer<U: Into<JObject<'local>>, R>(
        &self,
        sibling: &View<'frame, 'local, U>,
        run: impl FnOnce(&mut java::Java<'_, 'local>, &T, &U) -> Result<R>,
    ) -> Result<R> {
        let (left, _) = self.local()?;
        let (right, peer) = sibling.local()?;
        if !std::ptr::eq(left, right) {
            return Err(jni::errors::Error::WrongObjectType);
        }
        self.with_java(|java, object| run(java, object, peer))
    }

    fn local(&self) -> Result<(Frame<'frame, 'local>, &T)> {
        match &self.inner {
            // This covers generated getters and writes, bulk snapshots,
            // screen tests, command contexts and unrestricted JNI access.
            Backing::Live(frame, _) if UNCONFINED_EVENTS && frame.off_owner => {
                Err(jni::errors::Error::SecurityViolation)
            }
            Backing::Live(frame, raw) => Ok((*frame, raw)),
            #[cfg(feature = "parallel")]
            Backing::Shared(_) => Err(jni::errors::Error::WrongObjectType),
        }
    }
    #[cfg(feature = "parallel")]
    fn remote(proxy: threaded::Proxy<'frame>) -> Self {
        Self {
            inner: Backing::Shared(proxy),
        }
    }
}

#[cfg(feature = "parallel")]
impl<'local, T: Into<JObject<'local>>> View<'_, 'local, T> {
    fn slot(&self, reader: threaded::Proxy<'_>) -> Result<usize> {
        match &self.inner {
            Backing::Shared(arg) => arg.slot_for(reader),
            Backing::Live(..) => Err(jni::errors::Error::WrongObjectType),
        }
    }
}

#[doc(hidden)]
pub struct Arguments<'frame, 'local> {
    pub slots: [Stored<'frame, 'local>; 6],
    pub scalars: [i64; 4],
    pub samples: EventSamples,
}

// Signatures in dead Rust code still have to type-check. An inactive type
// has no Java class name, class loader, method table or JNI implementation.
#[cfg(rf_facade)]
macro_rules! opaque {
    ($ty:ident) => {
        pub struct $ty<'l>(jni::objects::JObject<'l>);
        impl<'l> AsRef<jni::objects::JObject<'l>> for $ty<'l> {
            fn as_ref(&self) -> &jni::objects::JObject<'l> {
                &self.0
            }
        }
        impl<'l> From<$ty<'l>> for jni::objects::JObject<'l> {
            fn from(value: $ty<'l>) -> Self {
                value.0
            }
        }
    };
}

#[cfg(rf_subset)]
#[doc(hidden)]
pub const SELECTION: &[u8] = include_bytes!(env!("RF_SELECTION"));
#[cfg(not(rf_subset))]
#[doc(hidden)]
pub const SELECTION: &[u8] = b"";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[doc(hidden)]
pub enum Policy {
    Notify,
    StopOnFalse,
    StopOnTrue,
    Consume,
    AllTrue,
    FirstNonPass,
    FirstNonNull,
    FirstEventResult,
    FirstTriState,
    Ordered,
    FirstSleepingProblem,
    ChainComponent,
    ChainPosition,
    ChainDirection,
}

/// Reachable calls leave their names in the discovery library. The compiler
/// must treat the return as unknown so a second call after `?` stays live.
/// The packager rejects any remaining guard in the final library.
#[inline(never)]
#[cold]
#[doc(hidden)]
pub fn omitted<T>(name: &'static str) -> Result<T> {
    eprintln!("unresolved Rust Fabric binding {name}");
    std::hint::black_box(Err(jni::errors::Error::NullPtr(name)))
}

include!("signatures.rs");
include!(env!("RF_BINDINGS"));

impl<'frame, 'local> Minecraft<'frame, 'local> {
    /// Current GUI screen, or None during normal gameplay.
    pub fn screen(&self) -> Result<Option<Screen<'frame, 'local>>> {
        self.gui()?.screen()
    }
}

mod projected {
    pub trait Screen {}
}

/// Only projected screen markers can participate in generated Java filters.
#[doc(hidden)]
pub trait EventScreen: ScreenType + projected::Screen {
    const NAME: &'static str;
}

pub trait ScreenType {
    fn matches(screen: &Screen<'_, '_>) -> Result<bool>;
}
impl Screen<'_, '_> {
    /// Equivalent to Java instanceof, with a cached class lookup.
    pub fn is<T: ScreenType>(&self) -> Result<bool> {
        T::matches(self)
    }
    #[cfg(rf_screens)]
    fn test<T: Reference + 'static>(&self) -> Result<bool> {
        #[cfg(feature = "parallel")]
        if let Backing::Shared(reader) = &self.inner {
            return reader.read(std::any::type_name::<T>(), vec![], |objects, id| {
                let Stored::Screen(screen) = &objects[id] else {
                    return Err(jni::errors::Error::WrongObjectType);
                };
                screen.test::<T>()
            });
        }
        let (frame, raw) = self.local()?;
        let mut env = frame.env_mut()?;
        let class = T::lookup_class(&env, &LoaderContext::None)?;
        env.is_instance_of(raw, &**class)
    }
}

impl<'frame, 'local> TooltipComponent<'frame, 'local> {
    /// Return a client tooltip built by a typed Java adapter in this frame.
    /// The JVM checks the returned object's class before delivery.
    pub fn client_tooltip_with_java(
        &self,
        create: impl FnOnce(&mut java::Java<'_, 'local>, &JObject<'local>) -> Result<JObject<'local>>,
    ) -> Result<ClientTooltipComponent<'frame, 'local>> {
        #[cfg(any(not(rf_facade), rf_live = "type.ClientTooltipComponent"))]
        {
            let (frame, input) = self.local()?;
            let mut env = frame.env_mut()?;
            let object = create(
                &mut java::Java {
                    env: &mut env,
                    bridge: &frame.bridge,
                },
                input.as_ref(),
            )?;
            if object.is_null() {
                return Err(jni::errors::Error::NullPtr("client_tooltip_with_java"));
            }
            let client = env.cast_local::<raw::ClientTooltipComponent>(object)?;
            Ok(View::new(frame, client))
        }
        #[cfg(all(rf_facade, not(rf_live = "type.ClientTooltipComponent")))]
        {
            let _ = create;
            omitted("__rustfabric_use_v2[type.ClientTooltipComponent]__")
        }
    }
}

impl<'frame, 'local> Inventory<'frame, 'local> {
    /// Retains slot numbers, including empty slots. Each local reference
    /// is released when its item is dropped.
    pub fn iter(&self) -> Result<impl Iterator<Item = Result<ItemStack<'frame, 'local>>> + '_> {
        Ok((0..self.size()?).map(|i| self.stack(i)))
    }
}
