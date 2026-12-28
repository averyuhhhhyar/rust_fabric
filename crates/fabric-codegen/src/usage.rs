//! A package carries the same compact binding selection in each native library.
use super::{
    Argument, CATALOG, Class, Event, Member, PROJECTION, Projection, Report, STATICS, catalog,
    emit, projection,
};
use anyhow::{Context, Result, ensure};
use data_encoding::HEXLOWER;
use heck::ToSnakeCase;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

/// Saturation hints are available only for selected tick events. Larger
/// registration sets keep using Rust's capacity check for subsequent slots.
pub const ADMISSION_WORDS: usize = 32;
pub const PREFIX: &str = "__rustfabric_use_v2[";
pub const SUFFIX: &str = "]__";
pub const HELPERS: [&str; 4] = [
    "table.items",
    "table.blocks",
    "snapshot.Inventory",
    "snapshot.ItemStack",
];
/// Slot presence is intrinsic to both snapshot shapes. Other columns are
/// transferred only when the linked Rust code can observe their values.
pub const STACK_FIELDS: [&str; 6] = [
    "field.item",
    "field.count",
    "field.damage",
    "field.max_damage",
    "field.is_stackable",
    "field.name",
];

pub fn marker(name: &str) -> String {
    format!("{PREFIX}{name}{SUFFIX}")
}

/// Read only the retained, link-reachable references. Sources, names of
/// Rust variables, comments and debug information are never used for selection.
pub fn markers(bytes: &[u8]) -> Result<BTreeSet<String>> {
    let mut keys = BTreeSet::new();
    let mut rest = bytes;
    while let Some(i) = rest.iter().position(|&b| b == b'_') {
        rest = &rest[i..];
        if let Some(value) = rest.strip_prefix(PREFIX.as_bytes()) {
            let n = value
                .windows(SUFFIX.len())
                .position(|part| part == SUFFIX.as_bytes())
                .context("truncated Fabric usage marker")?;
            ensure!(n > 0, "empty Fabric usage marker");
            ensure!(
                n < 240,
                "Fabric usage marker is {n} bytes, limit 239. For a long tick predicate, move part of the condition to when_rust()"
            );
            keys.insert(std::str::from_utf8(&value[..n])?.to_owned());
            rest = &value[n + SUFFIX.len()..];
        } else {
            rest = &rest[1..];
        }
    }
    Ok(keys)
}

pub(super) fn method_name(class: &Class, m: &Member, members: &[Member]) -> String {
    let name = &m.name;
    let mut rust = class.rename.get(name).cloned().unwrap_or_else(|| {
        name.strip_prefix("get")
            .filter(|suffix| !suffix.is_empty())
            .unwrap_or(name)
            .to_snake_case()
    });
    if !m.parameters.is_empty() && members.iter().filter(|other| other.name == *name).count() > 1 {
        rust.push_str("_with_");
        rust.push_str(&m.parameters.join("_").to_snake_case());
    }
    if syn::parse_str::<syn::Ident>(&rust).is_err() {
        rust.push('_');
    }
    rust
}

pub(super) fn class_for<'a>(api: &'a Projection, name: &str) -> Option<&'a String> {
    api.classes
        .iter()
        .filter(|(_, c)| !c.callback_only)
        .find(|(ty, c)| {
            ty.as_str() == name
                || c.java == name
                || c.java
                    .rsplit('.')
                    .next()
                    .is_some_and(|n| n.split('$').eq(name.split('.')))
        })
        .map(|(ty, _)| ty)
}

pub(super) fn screen(ty: &str) -> bool {
    ty.ends_with("Screen") && ty != "Screen"
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Probe,
    Selected,
    Full,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Selection {
    pub api: String,
    pub mode: Mode,
    pub calls: BTreeSet<String>,
}

/// Only send as many JNI parameters as the selected callbacks require.
#[derive(Clone, Copy, Serialize, Default, Debug, PartialEq, Eq)]
pub struct Layout {
    pub objects: usize,
    pub scalars: usize,
}
impl Layout {
    fn new(events: &[Event], filters: &crate::filters::Groups, commands: bool) -> Result<Self> {
        let mut layout = Self::default();
        for event in events {
            let mut width = Self::arguments(event);
            // Only a combined command adapter returns a catalog via the same call.
            if commands && event.command_registration() {
                ensure!(
                    (width.objects, width.scalars) == (2, 1)
                        && event.args.iter().map(|arg| arg.ty.as_str()).eq([
                            "ServerCommandDispatcher",
                            "CommandBuildContext",
                            "CommandSelection"
                        ]),
                    "invalid server command registration layout"
                );
                width.objects += 1;
            }
            if let Some(groups) = filters.get(&event.id) {
                // The first 64 eligibility bits cross as a scalar. An optional
                // long[] carries overflow words only when registrations exceed 64.
                let snapshot = crate::filters::Snapshot::union(groups);
                width.objects += crate::filters::captures(groups).count()
                    + 1
                    + usize::from(snapshot.inventory)
                    + usize::from(snapshot.overflow() > 0);
                width.scalars += 1 + snapshot.inline();
            }
            layout.scalars = layout.scalars.max(width.scalars);
            layout.objects = layout.objects.max(width.objects);
        }
        ensure!(
            layout.objects <= 6 && layout.scalars <= 4,
            "event exceeds the native argument layout"
        );
        Ok(layout)
    }

    pub(super) fn arguments(event: &Event) -> Self {
        // These projections send snapshots and a result holder. Raw Fabric
        // parameter counts do not describe the native signature.
        match event.behavior {
            super::Behavior::PermissionRequest | super::Behavior::PrepareOffline => {
                return Self {
                    objects: 3,
                    scalars: 3,
                };
            }
            super::Behavior::CombinedFluids | super::Behavior::ItemFluids => {
                return Self {
                    objects: 2,
                    scalars: 2,
                };
            }
            _ => {}
        }
        if event.behavior == super::Behavior::ChainPosition {
            // Three live arguments, a result array and four primitive lanes
            // for the presence bit and the exact coordinates.
            return Self {
                objects: 4,
                scalars: 4,
            };
        }
        // The trailing consumed flag shares an object slot as a null/non-null
        // marker so AFTER_MOUSE_SCROLL still fits the four exact doubles.
        let scalars = event.args.iter().filter(|a| a.scalar()).count()
            - usize::from(event.behavior == super::Behavior::Consume);
        Self {
            objects: event.args.len() - scalars + usize::from(event.behavior.object_result()),
            scalars,
        }
    }
}

#[derive(Serialize)]
pub struct Plan {
    pub selection: Selection,
    pub retained: BTreeMap<String, BTreeSet<String>>,
    pub events: Vec<Event>,
    /// A lifecycle-only JOIN shares the adapter and subscription protocol
    /// without widening the native arguments on every client tick.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_join: Option<Box<Event>>,
    /// Invalidation endpoints with no user callback and no native entry.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held_cleanup: Vec<Event>,
    /// Server ownership for decorators with no native lifecycle listeners.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub decoration_hooks: Vec<Event>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub filters: crate::filters::Groups,
    pub layout: Layout,
}

// Only the embedded inputs are shared. Regeneration hashes its own catalog
// and static signatures, and each plan resolves the selection independently.
static INPUTS: LazyLock<(Projection, Report)> = LazyLock::new(|| (projection(), catalog()));

pub fn fingerprint() -> String {
    static FINGERPRINT: LazyLock<String> = LazyLock::new(|| schema_fingerprint(CATALOG, STATICS));
    FINGERPRINT.clone()
}

pub(super) fn schema_fingerprint(catalog: &str, statics: &str) -> String {
    let mut digest = Sha256::new();
    // The generated method catalog alone cannot distinguish incompatible
    // wire formats used by the hand-written Java and Rust bulk helpers.
    digest.update(b"rust-fabric:slots-v2:presence:commands-v3:scoped-spans-v1:server-feedback-v2");
    digest.update(b":styled-hover-v1:flag128:count4096:end-tint");
    digest.update(b":translated-hover-v1:flag256:no-tint");
    digest.update(b":player-context-v1:sparse-snapshot-v1:flight-time-v1");
    digest.update(b":tick-filters-v1:mask64:captures");
    digest.update(b":vulkan-v4:client-ui-v1:sections-v1:explicit-services");
    digest.update(b":client-keys-v1:RFK1:action8:input8:category8:context8:query-object-iii-z");
    digest.update(b":sections-v2:entity-flag:light-flag:block-and-sky-nibbles");
    digest
        .update(b":sections-v3:leaf-coverage:option17:flag8:xyz-pairs:6x16x16:be32-low-bit-first");
    digest.update(b":neighborhood-v1:52464e01:xyz-sky:20x20x20:27-xzy:kind-quarts-planes");
    digest.update(b":tick-ready-v1:512-publication-words");
    digest.update(b":screen-factory-v1:before-init:consume-object");
    digest.update(b":model-factory-v1:worker-id:geometry-occlusion");
    digest.update(b":item-fluid-factory-v1:scope-record");
    digest.update(b":interactions-v1:side-hand-mask64");
    digest.update(b":tick-snapshot-v1:slots-v2:position-velocity-health:3-inline:4-overflow");
    digest.update(b":level-context-v1:dimension-type-name");
    digest.update(b":command-level-v1:server-level-local");
    digest.update(b":command-suggestions-v2:exact-high-bits-10:utf16-offset-plus-one");
    digest.update(b":command-source-v1:command-source-stack-local");
    digest.update(b":block-updates-v1:skip-neighbors1:skip-place2:validate4:skip-paths8:light16");
    digest.update(b":destroy-blocks-v1:native-xyz-i32:drops-bool:budget-i32:ids-done-status-size-i32:0-complete-1-budget-2-refused:take-entities");
    digest.update(b":entity-points-v1:native-xyz-i32:ids-size-i32:take-entities");
    digest.update(b":block-properties-v1:lines-tabs");
    digest.update(b":biomes-v1:key-lines:batch-local-i32:xyz-slot");
    digest.update(format!(
        ":tick-admission-v2:{ADMISSION_WORDS}-words-per-selected-event"
    ));
    digest.update(b":tick-session-v3:optional-i64:client-slot32:play-generation31:join");
    digest.update(b":interaction-held-v2:actor-identity:command-level:slot-u16");
    digest.update(b":client-play-v1:install-minus2:negative-index-offset3:owner-peer-i64:codecs");
    digest.update(b":server-play-v2:bounded-bytes:session-i64:optional-owner");
    digest.update(
        b":lookups-v2:RFL2:kind8-block0-entity1-blockfallback2-entityfallback3:u16-api:u16-target:slot-id-xyz-face-i32:present32+value32",
    );
    digest.update(
        b":attribute-events-v1:context-type-name-base64:actor-name-effect-amount64-kind32-add",
    );
    digest.update(b":component-default-v1:context-id-slot-present32-value32");
    digest.update(b":components-v1:RFP1:u16-key:bool1:slot32-stack-identity:present32+value32");
    digest.update(b":biome-spawns:0=probability-f32:1=type16-charge-f64-budget-f64:2=type16");
    digest.update(b":biome-features-v5:RFO5:id16:biome-kind3-vegetation8-climate16-spawns24-placed32-structure64:optional-key16+placed16+structure16:flags8:rain1+value2-temp4f32-downfall8f32-rgb16+32+64");
    digest.update(
        b":attachments-v2:RFA1:u16-key:flags-bool1-persistent2-copy4-watch8:slot32:present32+value32:observe-slot32-uuid128-before64-after64",
    );
    digest
        .update(b":fire-block-v1:RFB1:sound128:RFC2:target16-op10block11tag-fire16-ignite8-burn8");
    digest.update(
        b":sound-v1:RFC2:key16-op12-range-f32:play-ui-object-event-source-volume-pitch-status32",
    );
    digest.update(b":fire-tag-v1:RFC2:tag16-op9-ignite8-burn8");
    digest.update(b":dynamic-path-v1:RFC2:op8:slot-xyz-min-height-light4-neighbor1-path32");
    digest.update(b":hero-gift-v1:RFC2:table16-op7-profession16");
    digest.update(b":game-event-v1:RFC2:6-radius8-frequency8:emit-id-xyz32-status32");
    digest.update(
        b":registry-tables-v1:RFC2:key16:fire8x2-path8x2-next16-wax16-farmer:RFB1-light128-age8",
    );
    digest.update(
        b":creative-tabs-v1:RFT1:u16-key:op8:title-icon-or-visibility8-anchor-count16-items",
    );
    digest.update(b":registry-sync-v1:mask:add-remap:item-block-fluid-entity_type:raw-id-identifier-object:state-i32-pairs");
    digest.update(b":tag-key-v1:server-or-level:i32-item-block-fluid-entity_type-biome-enchantment-potion-structure:tag:entry:bool");
    digest.update(
        b":mod-protocol-v1:RFQ1:be16-key,op1+4|op2+1:64k:RFQ2:5:RFQ3:2:be16-utf8:4096:1mib",
    );
    digest.update(b":server-data-v1:RFD1:u16-utf8-pack:u32-bytes:64-layers:1mib");
    digest.update(
        b":rules-v1:RFR1:u16-key:u8-bool1-category2-watch16:i32-default-min-max:i32-slot-value",
    );
    digest.update(b":content-menus-v1:RFMN:u16-key:u16-title-utf8:u8-rows:int32-payload:slots-v2");
    digest.update(b":custom-fluids-v1:RFF1:id16-renew1-tint2-delay8-decay8-slope8-light8-optargb32-still16-flow16");
    digest.update(b":item-fluids-v1:RFC1:full16-zero8-empty16-fluid16-droplets64");
    digest.update(b":storage-hand-v1:player_xyzd_hand32-plain-qty64-policy32-fill8");
    digest.update(b":table-read-v1:provider8-path8:fire-i32x2");
    digest.update(b":state-rule-v1:RFC2:13-copper-8keys16:14-path-light4-neighbor1-lit3x32");
    digest.update(b":render-data-v1:RFB1:sound-bit64:i32be:view-i32-biome-id");
    digest.update(b":item-store-v1:RFB1:lighting-bit32-slotcount8-limit8-mask8");
    digest.update(b":storage-v3:RFB1:bit128-capacity64-mask8:lighting-bit16-channel16-capacity64-mask8:face32-family32-optional-channel:views-u16id-components8-amount64-capacity64:qty64-policy32-operation32-target_xyzd32");
    digest.update(b":block-switch-v1:RFB1:lighting-bit64:slot-xyz-facing-lit32-decision32");
    digest.update(b":content-blocks-v1:RFB1:be-u16-ascii:u8-strength1-tool2-noCollision4-noOcclusion8-use16-entity32-tick64:light8:sound8:strength-f32x2:initial-i32");
    digest.update(
        b":food-v1:RFI1:count-bit128:nutrition8-always8-saturation-modifier-f32-duration16",
    );
    digest.update(b":content-items-v1:RFI1:be-u16-ascii:u8-count:i32-uses:u8-rarity-fire8-use16-tab32:tab-u16-ascii:egg64-u16-ascii:block128");
    digest.update(b":mob-attributes2:n8:key16:f64:flags8:range64x2:mod8:key16:f64:op8");
    digest.update(b":mob-goals4:n8:priority8:flags8:target16:dispatch-iiiifij-j");
    digest.update(b":mob-spawn32:weight16:min8:max8:selector8:key16:mask8:surface16:y32x2:light8x2:predicate-iiiiiii-i");
    digest.update(
        b":mob-render64:mask32:texture16:variant16:shadow32:atlas16x2:count8:xyz16:whd8:uv16",
    );
    digest.update(b":mob-animation:bob8:period16:sway8:mob-layers:count8:mask32:texture16:cubes8:xyz16:whd8:uv16");
    digest.update(b":content-mobs-v1:RFM1:be-u16-ascii:category8:persistent8:width32:height32:range32:interval32:factory-ii-j");
    digest.update(b":network-delivery-v2:shared-local:off-owner-sign-bit");
    digest.update(b":server-events-v1:command-i32-revision32:play-revision32");
    digest.update(b":object-chain-v1:component:0-keep:1-replace:position:flag-xyz-f64:2-clear");
    digest.update(b":message-chain-v1:char-array-holder:0-keep:1-replace");
    digest.update(b":command-registration-v1:dispatcher-context-catalog:selection-ordinal");
    for key in STACK_FIELDS {
        digest.update(key);
    }
    digest.update(PROJECTION);
    digest.update(statics);
    digest.update(catalog);
    HEXLOWER.encode(&digest.finalize())[..16].to_string()
}

/// Retaining ordinary bindings must never install a UI, request optional
/// GPU features or start a world stream. These roots need linked callers
/// even for the full API. Their dependencies are reached through the graph.
pub fn client_registration(key: &str) -> bool {
    matches!(
        key,
        "client.play"
            | "client.keys"
            | "client.sound.play.v1"
            | "client.keys.consume_click.v1"
            | "client.options"
            | "client.startup"
            | "client.sections"
            | "client.light"
            | "client.leaf_coverage"
            | "client.neighborhood"
            | "vulkan.frame"
            | "vulkan.world"
            | "vulkan.prepare"
            | "vulkan.ray_query"
    )
}

const REGISTRY_SYNC_KEYS: [&str; 8] = [
    "content.sync_add_item",
    "content.sync_add_block",
    "content.sync_add_fluid",
    "content.sync_add_entity_type",
    "content.sync_remap_item",
    "content.sync_remap_block",
    "content.sync_remap_fluid",
    "content.sync_remap_entity_type",
];

const TAG_KEYS: [&str; 8] = [
    "content.tag_item",
    "content.tag_block",
    "content.tag_fluid",
    "content.tag_entity_type",
    "content.tag_biome",
    "content.tag_enchantment",
    "content.tag_potion",
    "content.tag_structure",
];

/// A full build skips the discovery pass. Keep optional registrations
/// off until an actual linked call requests them in the first library.
pub fn linked_registration(key: &str) -> bool {
    matches!(
        key,
        "content.items"
            | "content.builtin_packs"
            | "content.datagen"
            | "content.data"
            | "content.food"
            | "content.item_use"
            | "content.creative"
            | "content.registry_tables"
            | "content.weathering"
            | "content.hero_gift"
            | "content.game_event"
            | "content.fire_read"
            | "content.path_read"
            | "content.table_read"
            | "content.static_path"
            | "content.copper_collection"
            | "content.game_event.emit.v1"
            | "content.fire_block"
            | "content.flame_block"
            | "content.flame_tag"
            | "content.sound"
            | "content.fire_tag"
            | "content.fire_odds"
            | "content.dynamic_path"
            | "content.path_kinds"
            | "content.land_path"
            | "content.oxidation"
            | "content.waxing"
            | "content.farmer_compost"
            | "content.creative_tabs"
            | "content.tab_create"
            | "content.tab_edit"
            | "content.custom_fluids"
            | "content.item_fluids"
            // A handler requires live container rules. In a full build retain
            // both only after discovery links the actual subscription.
            | "event.FluidStorage.GENERAL_COMBINED_PROVIDER"
            | "event.FluidStorage.COMBINED_ITEM_API_PROVIDER"
            | "content.fluids.fill.v1"
            | "content.fluids.drain.v1"
            | "content.storage_hand"
            | "content.storage_update"
            | "content.resource_read"
            | "content.item_store"
            | "content.resource_tank"
            | "content.resources.insert.v1"
            | "content.resources.extract.v1"
            | "content.resources.move.v1"
            | "content.resource_lookup"
            | "content.resource_access"
            | "content.resource_write"
            | "content.inventory_read"
            | "content.inventory.insert.v1"
            | "content.inventory.extract.v1"
            | "content.inventory.move.v1"
            | "content.fluids.move.v1"
            | "content.inventory_access"
            | "content.inventory_write"
            | "content.storage_access"
            | "content.storage_read"
            | "content.storage_write"
            | "content.storage_insert"
            | "content.storage_extract"
            | "content.storage_move"
            | "content.storage.move.v1"
            | "content.fluid_read"
            | "content.fluid_tank"
            | "content.fluids.insert.v1"
            | "content.fluids.extract.v1"
            | "content.transfer_api"
            | "content.fluid_access"
            | "content.fluid_write"
            | "content.providers"
            | "content.render_data"
            | "content.render_read"
            | "content.biome_read"
            | "content.getter"
            | "content.block_lookup"
            | "content.entity_lookup"
            | "content.block_provider"
            | "content.entity_provider"
            | "content.block_fallback"
            | "content.entity_fallback"
            | "content.lookups"
            | "content.lookup_read"
            | "content.components"
            | "content.component_read"
            | "content.component_access"
            | "content.components.default.v1"
            | "content.components.builder.v1"
            | "content.components.dirty.v1"
            | "content.components.set.v1"
            | "content.has_placement"
            | "content.valid_structure"
            | "content.biome_spawns"
            | "content.climate"
            | "content.placements"
            | "content.biome_features"
            | "content.vegetation"
            | "content.biome_ores"
            | "content.attachments"
            | "content.attachments.observe.v1"
            | "content.attachment_access"
            | "content.attachment_read"
            | "content.attachments.set.v1"
            | "content.registry_sync"
            | "content.sync_add"
            | "content.sync_remap"
            | "content.sync_add_item"
            | "content.sync_add_block"
            | "content.sync_add_fluid"
            | "content.sync_add_entity_type"
            | "content.sync_remap_item"
            | "content.sync_remap_block"
            | "content.sync_remap_fluid"
            | "content.sync_remap_entity_type"
            | "content.tag_access"
            | "content.tag_item"
            | "content.tag_block"
            | "content.tag_fluid"
            | "content.tag_entity_type"
            | "content.tag_biome"
            | "content.tag_enchantment"
            | "content.tag_potion"
            | "content.tag_structure"
            | "protocol.install"
            | "protocol.register"
            | "protocol.order"
            | "protocol.version"
            | "protocol.remote"
            | "protocol.get"
            | "protocol.all"
            | "protocol.api"
            | "protocol.rows"
            | "protocol.local"
            | "content.server_data"
            | "content.rules"
            | "content.rule_access"
            | "content.rule_read"
            | "content.rules.set.v1"
            | "content.rule_change"
            | "content.menus"
            | "content.menus.open.v1"
            | "content.menu_current"
            | "content.menu_payload"
            | "content.menu_slot"
            | "content.blocks"
            | "content.block_entity"
            | "content.blocks.switch.v1"
            | "content.block_tick"
            | "content.block_use"
            | "content.block_item"
            | "content.mobs"
            | "content.attributes.base.v1"
            | "content.attributes.builder.v1"
            | "content.attribute_instances"
            | "content.attributes.transient.v1"
            | "content.attributes.remove.v1"
            | "content.mob_attributes"
            | "content.mob_goals"
            | "content.mob_predicate"
            | "content.mob_spawn"
            | "content.mob_render"
            | "content.mob_animation"
            | "content.mob_layers"
            | "content.spawn_egg"
            | "server.held_filters"
            | "server.play"
    ) || client_registration(key)
}

impl Selection {
    pub fn new(mode: Mode, calls: BTreeSet<String>) -> Self {
        Self {
            api: fingerprint(),
            mode,
            calls,
        }
    }
    pub fn plan(&self) -> Result<Plan> {
        ensure!(
            self.api == fingerprint(),
            "Fabric API version mismatch. Rebuild the CLI and mod from the same checkout"
        );
        let (api, report) = &*INPUTS;
        plan(api, report, self.clone())
    }
}

impl Plan {
    /// A combined adapter shares one subscriber with the command catalog.
    pub fn command_registration(&self) -> Option<&Event> {
        if !self.includes("server.commands") {
            return None;
        }
        self.events.iter().find(|e| e.command_registration())
    }

    /// Every generated Java event, including lifecycle-only subscriptions.
    pub fn adapter_events(&self) -> impl Iterator<Item = &Event> {
        self.events
            .iter()
            .chain(self.session_join.as_deref())
            .chain(&self.held_cleanup)
            .chain(&self.decoration_hooks)
    }

    /// A server callback can publish the first listener for a shared or
    /// server event. A client receiver can also subscribe to a client event.
    pub fn server_revisions(&self) -> bool {
        !self.probing()
            && (self.includes("server.commands") || self.includes("server.play"))
            && self
                .events
                .iter()
                .any(|event| !event.client || self.includes("client.play"))
    }

    pub fn decorates_chat(&self) -> bool {
        self.includes("event.ServerMessageDecoratorEvent.EVENT")
    }

    pub fn held_interactions(&self) -> bool {
        self.includes("server.held_gate")
    }

    pub fn filtered_interactions(&self) -> bool {
        self.filters
            .values()
            .flatten()
            .any(|filter| filter.interaction.is_some())
    }

    /// Each saturated listener marks its own bit. Events without a bounded
    /// queue or skip-if-busy registration consume no space in the busy table.
    pub fn admission(&self) -> impl Iterator<Item = (i32, usize)> + '_ {
        self.filters
            .iter()
            .filter(|(_, groups)| groups.iter().any(|group| group.admission))
            .enumerate()
            .map(|(index, (&id, _))| (id, 512 + ADMISSION_WORDS * index))
    }

    /// Only subscriptions explicitly requesting disconnect cancellation
    /// transport a per-owner connection token on the native dispatch.
    pub fn scoped_ticks(&self) -> bool {
        self.filters.values().flatten().any(|group| group.scoped)
    }

    pub fn publication_words(&self) -> usize {
        512 + ADMISSION_WORDS * self.admission().count()
    }

    pub fn filtered_ticks(&self) -> bool {
        self.filters
            .values()
            .flatten()
            .any(|filter| filter.interaction.is_none())
    }

    pub fn includes(&self, key: &str) -> bool {
        self.retained.contains_key(key)
    }
    pub fn has_type(&self, name: &str) -> bool {
        self.includes(&format!("type.{name}"))
    }
    pub fn full(&self) -> bool {
        self.selection.mode == Mode::Full
    }
    pub fn probing(&self) -> bool {
        self.selection.mode == Mode::Probe
    }
    pub fn snapshots(&self) -> bool {
        self.includes("snapshot.Inventory") || self.includes("snapshot.ItemStack")
    }
    pub fn snapshot_ids(&self) -> bool {
        self.snapshots() && self.includes("field.item")
    }
}

fn dependencies(api: &Projection, owner: &str, m: &Member) -> Vec<String> {
    let mut deps = vec![format!("type.{owner}")];
    let ty = m
        .java_type
        .strip_prefix("List<")
        .and_then(|t| t.strip_suffix('>'))
        .unwrap_or(&m.java_type);
    for name in &m.parameters {
        if let Some(target) = class_for(api, name) {
            deps.push(format!("type.{target}"));
            if api.classes[target].by_value {
                deps.push(format!("to_java.{target}"));
            }
        }
    }
    let desc = m.descriptor.rsplit(')').next().unwrap();
    let result = api
        .classes
        .iter()
        .find(|(_, spec)| !spec.callback_only && spec.matches_descriptor(desc))
        .map(|(name, _)| name)
        .or_else(|| class_for(api, ty));
    if let Some(target) = result {
        deps.push(format!("type.{target}"));
        if api.classes[target].by_value {
            deps.push(format!("from_java.{target}"));
        }
    }
    deps
}

fn type_of(arg: &Argument) -> Option<String> {
    ((arg.by_value || !arg.scalar()) && arg.ty != "String").then(|| format!("type.{}", arg.ty))
}

pub(super) fn plan(api: &Projection, report: &Report, selection: Selection) -> Result<Plan> {
    let mut graph = BTreeMap::new();
    for (name, ms) in &report.generated {
        graph.insert(format!("type.{name}"), vec![]);
        if api.classes[name].by_value {
            for direction in ["to_java", "from_java"] {
                graph.insert(format!("{direction}.{name}"), vec![format!("type.{name}")]);
            }
        }
        if screen(name) {
            graph.insert(
                format!("screen.{name}"),
                vec![format!("type.{name}"), "type.Screen".into()],
            );
        }
        for m in ms {
            let key = format!("method.{name}.{}", method_name(&api.classes[name], m, ms));
            ensure!(
                graph
                    .insert(key.clone(), dependencies(api, name, m))
                    .is_none(),
                "colliding Rust binding {key}"
            );
        }
    }
    for result in [
        "InteractionResult",
        "EventResult",
        "BedSleepingProblem",
        "TriState",
    ] {
        graph.insert(format!("type.{result}"), vec![]);
    }
    for e in &report.events {
        let key = e.key();
        ensure!(
            graph
                .insert(
                    key.clone(),
                    e.args
                        .iter()
                        .filter(
                            |arg| e.behavior != super::Behavior::ChainPosition || arg.ty != "Vec3"
                        )
                        .filter(|_| !e.behavior.projected_provider())
                        .filter_map(type_of)
                        .chain(match e.behavior {
                            super::Behavior::CombinedFluids | super::Behavior::ItemFluids =>
                                Some("content.item_fluids".into()),
                            super::Behavior::FirstNonPass | super::Behavior::FirstNonNull =>
                                Some("type.InteractionResult".into()),
                            super::Behavior::FirstEventResult => Some("type.EventResult".into()),
                            super::Behavior::FirstItemStack => Some("type.ItemStack".into()),
                            super::Behavior::FirstTooltip =>
                                Some("type.ClientTooltipComponent".into()),
                            super::Behavior::FirstTriState => Some("type.TriState".into()),
                            super::Behavior::FirstSleepingProblem =>
                                Some("type.BedSleepingProblem".into()),
                            _ => None,
                        })
                        .collect()
                )
                .is_none(),
            "duplicate event {key}"
        );
    }
    let filters = crate::filters::collect(api, &report.events, selection.calls.iter(), &mut graph)?;
    // The static translator verifies the keys and resolves the complete
    // transitive graph against the production class files during generation.
    for key in selection
        .calls
        .iter()
        .filter(|key| key.starts_with("static.") || key.starts_with("reflect."))
    {
        graph.insert(key.clone(), vec![]);
    }
    for helper in ["nearby_blocks", "options", "startup"] {
        graph.insert(format!("client.{helper}"), vec![]);
    }
    ensure!(
        api.private_writes
            .contains_key("content.attachments.set.v1"),
        "missing attachment write"
    );
    graph.insert("content.custom_fluids".into(), vec![]);
    graph.insert("content.transfer_api".into(), vec![]);
    graph.insert(
        "content.item_fluids".into(),
        vec!["content.transfer_api".into()],
    );
    graph.insert(
        "content.resource_lookup".into(),
        vec!["content.transfer_api".into()],
    );
    graph.insert(
        "content.item_store".into(),
        vec!["content.block_entity".into(), "content.transfer_api".into()],
    );
    graph.insert(
        "content.resource_tank".into(),
        vec![
            "content.resource_lookup".into(),
            "content.block_entity".into(),
        ],
    );
    graph.insert(
        "content.fluid_tank".into(),
        vec!["content.transfer_api".into(), "content.block_entity".into()],
    );
    graph.insert(
        "content.storage_access".into(),
        vec!["content.transfer_api".into(), "type.Direction".into()],
    );
    for key in ["content.storage_read", "content.storage_write"] {
        graph.insert(key.into(), vec!["content.storage_access".into()]);
    }
    graph.insert(
        "content.storage_update".into(),
        vec!["content.storage_access".into()],
    );
    graph.insert(
        "content.storage_hand".into(),
        vec![
            "content.fluid_access".into(),
            "content.storage.move.v1".into(),
            "type.InteractionHand".into(),
            "type.Player".into(),
        ],
    );
    for key in ["content.fluids.fill.v1", "content.fluids.drain.v1"] {
        graph.insert(key.into(), vec!["content.storage_hand".into()]);
    }
    for action in ["insert", "extract", "move"] {
        graph.insert(
            format!("content.storage_{action}"),
            vec!["content.storage_update".into()],
        );
    }
    ensure!(
        api.private_writes.contains_key("content.storage.move.v1"),
        "missing atomic storage move"
    );
    graph.insert(
        "content.storage.move.v1".into(),
        vec!["content.storage_move".into()],
    );
    for (kind, root) in [
        ("fluid", "fluids"),
        ("inventory", "inventory"),
        ("resource", "resources"),
    ] {
        let access = format!("content.{kind}_access");
        let write = format!("content.{kind}_write");
        let mut dependencies = vec!["content.storage_access".into()];
        if kind == "resource" {
            dependencies.push("content.resource_lookup".into());
        }
        graph.insert(access.clone(), dependencies);
        graph.insert(
            format!("content.{kind}_read"),
            vec![access.clone(), "content.storage_read".into()],
        );
        graph.insert(write.clone(), vec![access, "content.storage_write".into()]);
        for method in ["insert", "extract"] {
            let key = format!("content.{root}.{method}.v1");
            ensure!(
                api.private_writes.contains_key(&key),
                "missing storage write {key}"
            );
            graph.insert(
                key,
                vec![write.clone(), format!("content.storage_{method}")],
            );
        }
        graph.insert(
            format!("content.{root}.move.v1"),
            vec![write, "content.storage.move.v1".into()],
        );
    }
    graph.insert(
        "content.render_data".into(),
        vec!["content.block_entity".into()],
    );
    graph.insert("content.getter".into(), Vec::new());
    for key in ["content.render_read", "content.biome_read"] {
        graph.insert(key.into(), vec!["content.getter".into()]);
    }
    graph.insert("content.lookups".into(), vec!["type.Direction".into()]);
    for endpoint in ["content.providers", "content.lookup_read"] {
        graph.insert(endpoint.into(), vec!["content.lookups".into()]);
    }
    for (endpoint, kind) in [("block", "blocks"), ("entity", "mobs")] {
        graph.insert(
            format!("content.{endpoint}_provider"),
            vec!["content.providers".into(), format!("content.{kind}")],
        );
        graph.insert(
            format!("content.{endpoint}_fallback"),
            vec!["content.providers".into()],
        );
        graph.insert(
            format!("content.{endpoint}_lookup"),
            vec!["content.lookup_read".into()],
        );
    }
    for method in [
        "content.components.set.v1",
        "content.components.dirty.v1",
        "content.components.default.v1",
        "content.components.builder.v1",
        "content.attributes.base.v1",
        "content.attributes.builder.v1",
        "content.attributes.transient.v1",
        "content.attributes.remove.v1",
    ] {
        ensure!(
            api.private_writes.contains_key(method),
            "missing content write {method}"
        );
    }
    graph.insert("content.components".into(), vec![]);
    graph.insert(
        "content.component_access".into(),
        vec!["content.components".into(), "type.ItemStack".into()],
    );
    graph.insert(
        "content.component_read".into(),
        vec!["content.component_access".into()],
    );
    graph.insert("content.components.builder.v1".into(), vec![]);
    graph.insert(
        "content.components.default.v1".into(),
        vec![
            "content.components".into(),
            "content.components.builder.v1".into(),
            "type.ItemComponentContext".into(),
        ],
    );
    graph.insert("content.components.dirty.v1".into(), vec![]);
    graph.insert(
        "content.components.set.v1".into(),
        vec![
            "content.component_access".into(),
            "content.components.dirty.v1".into(),
            "type.Player".into(),
        ],
    );
    graph.insert("content.has_placement".into(), vec![]);
    graph.insert("content.valid_structure".into(), vec![]);
    graph.insert("content.biome_features".into(), vec![]);
    for key in [
        "content.biome_spawns",
        "content.climate",
        "content.placements",
    ] {
        graph.insert(key.into(), vec!["content.biome_features".into()]);
    }
    for key in ["content.biome_ores", "content.vegetation"] {
        graph.insert(key.into(), vec!["content.placements".into()]);
    }
    graph.insert("content.attachments".into(), vec![]);
    graph.insert(
        "content.attachment_access".into(),
        vec!["content.attachments".into()],
    );
    ensure!(
        api.private_writes
            .contains_key("content.attachments.observe.v1"),
        "missing per-target attachment listener registration"
    );
    for key in [
        "content.attachment_read",
        "content.attachments.set.v1",
        "content.attachments.observe.v1",
    ] {
        graph.insert(key.into(), vec!["content.attachment_access".into()]);
    }
    ensure!(
        api.private_writes.contains_key("content.rules.set.v1"),
        "missing game rule write"
    );
    graph.insert("content.registry_sync".into(), vec![]);
    for key in ["content.sync_add", "content.sync_remap"] {
        graph.insert(key.into(), vec!["content.registry_sync".into()]);
    }
    for key in REGISTRY_SYNC_KEYS {
        let helper = if key.starts_with("content.sync_add_") {
            "content.sync_add"
        } else {
            "content.sync_remap"
        };
        graph.insert(key.into(), vec![helper.into()]);
    }
    graph.insert("content.tag_access".into(), vec![]);
    for key in TAG_KEYS {
        graph.insert(key.into(), vec!["content.tag_access".into()]);
    }
    graph.insert("protocol.api".into(), vec![]);
    for (helper, parts) in [
        ("api", ["install", "version", "rows"].as_slice()),
        ("install", &["register", "order"]),
        ("rows", &["local", "remote"]),
        ("local", &["get", "all"]),
    ] {
        for part in parts {
            graph.insert(
                format!("protocol.{part}"),
                vec![format!("protocol.{helper}")],
            );
        }
    }
    graph.insert(
        "content.server_data".into(),
        ["SERVER_STARTING", "END_DATA_PACK_RELOAD", "SERVER_STOPPED"]
            .map(|event| format!("event.ServerLifecycleEvents.{event}"))
            .to_vec(),
    );
    graph.insert("content.rules".into(), vec![]);
    for key in ["content.rule_change", "content.rule_access"] {
        graph.insert(key.into(), vec!["content.rules".into()]);
    }
    for key in ["content.rule_read", "content.rules.set.v1"] {
        graph.insert(key.into(), vec!["content.rule_access".into()]);
    }
    ensure!(
        api.private_writes.contains_key("content.menus.open.v1"),
        "missing menu open write"
    );
    graph.insert("content.menus".into(), vec![]);
    for key in ["content.menus.open.v1", "content.menu_current"] {
        graph.insert(
            key.into(),
            ["content.menus", "type.Player", "type.ServerPlayer"]
                .map(String::from)
                .to_vec(),
        );
    }
    graph.insert(
        "content.menu_payload".into(),
        vec!["content.menu_current".into()],
    );
    graph.insert(
        "content.menu_slot".into(),
        [
            "content.menu_current",
            "snapshot.ItemStack",
            "type.ItemStack",
        ]
        .map(String::from)
        .to_vec(),
    );
    ensure!(
        api.private_writes.contains_key("content.blocks.switch.v1"),
        "missing block switch write"
    );
    graph.insert(
        "content.blocks.switch.v1".into(),
        vec!["content.blocks".into(), "type.Direction".into()],
    );
    graph.insert("content.block_entity".into(), vec!["content.blocks".into()]);
    graph.insert(
        "content.block_tick".into(),
        vec!["content.block_entity".into()],
    );
    graph.insert("content.blocks".into(), vec![]);
    graph.insert(
        "content.block_use".into(),
        [
            "content.blocks",
            "type.Player",
            "type.Level",
            "type.BlockPos",
            "type.InteractionResult",
        ]
        .map(String::from)
        .to_vec(),
    );
    graph.insert(
        "content.block_item".into(),
        vec!["content.blocks".into(), "content.items".into()],
    );
    graph.insert("content.builtin_packs".into(), vec!["content.data".into()]);
    graph.insert("content.datagen".into(), vec!["content.data".into()]);
    graph.insert("content.data".into(), vec![]);
    graph.insert("content.items".into(), vec![]);
    graph.insert("content.food".into(), vec!["content.items".into()]);
    graph.insert("content.mobs".into(), vec![]);
    graph.insert("content.attributes.builder.v1".into(), vec![]);
    graph.insert(
        "content.attributes.base.v1".into(),
        vec![
            "content.attributes.builder.v1".into(),
            "type.DefaultAttributeContext".into(),
        ],
    );
    graph.insert("content.attribute_instances".into(), vec![]);
    for key in [
        "content.attributes.transient.v1",
        "content.attributes.remove.v1",
    ] {
        graph.insert(key.into(), vec!["content.attribute_instances".into()]);
    }
    graph.insert("content.mob_attributes".into(), vec!["content.mobs".into()]);
    graph.insert("content.mob_goals".into(), vec!["content.mobs".into()]);
    graph.insert(
        "content.mob_predicate".into(),
        vec!["content.mob_spawn".into()],
    );
    graph.insert("content.mob_spawn".into(), vec!["content.mobs".into()]);
    graph.insert("content.mob_render".into(), vec!["content.mobs".into()]);
    for option in ["content.mob_animation", "content.mob_layers"] {
        graph.insert(option.into(), vec!["content.mob_render".into()]);
    }
    graph.insert(
        "content.spawn_egg".into(),
        vec!["content.items".into(), "content.mobs".into()],
    );
    graph.insert("content.creative".into(), vec!["content.items".into()]);
    graph.insert("content.fire_block".into(), vec!["content.blocks".into()]);
    for key in ["content.flame_block", "content.flame_tag"] {
        graph.insert(
            key.into(),
            vec![
                "content.fire_block".into(),
                "content.registry_tables".into(),
            ],
        );
    }
    graph.insert("content.weathering".into(), vec!["content.blocks".into()]);
    ensure!(
        api.private_writes
            .contains_key("content.game_event.emit.v1"),
        "missing game event write"
    );
    graph.insert("content.game_event.emit.v1".into(), vec![]);
    graph.insert("content.table_read".into(), vec![]);
    for key in ["content.path_read", "content.fire_read"] {
        graph.insert(key.into(), vec!["content.table_read".into()]);
    }
    graph.insert("content.registry_tables".into(), vec![]);
    for key in [
        "content.hero_gift",
        "content.game_event",
        "content.sound",
        "content.fire_tag",
        "content.fire_odds",
        "content.copper_collection",
        "content.path_kinds",
        "content.oxidation",
        "content.waxing",
        "content.farmer_compost",
    ] {
        graph.insert(key.into(), vec!["content.registry_tables".into()]);
    }
    for key in [
        "content.land_path",
        "content.dynamic_path",
        "content.static_path",
    ] {
        graph.insert(key.into(), vec!["content.path_kinds".into()]);
    }
    graph.insert("content.creative_tabs".into(), vec![]);
    for key in ["content.tab_create", "content.tab_edit"] {
        graph.insert(key.into(), vec!["content.creative_tabs".into()]);
    }
    graph.insert(
        "content.item_use".into(),
        [
            "content.items",
            "type.Player",
            "type.Level",
            "type.InteractionHand",
            "type.InteractionResult",
        ]
        .map(String::from)
        .to_vec(),
    );
    graph.insert("section.read".into(), vec![]);
    graph.insert("section.light".into(), vec!["section.read".into()]);
    graph.insert("section.stream".into(), vec!["section.read".into()]);
    graph.insert("section.clip".into(), vec!["section.read".into()]);
    ensure!(
        api.private_writes
            .contains_key("client.keys.consume_click.v1"),
        "missing key consumption write"
    );
    graph.insert(
        "client.keys.consume_click.v1".into(),
        vec!["client.keys".into()],
    );
    ensure!(
        api.private_writes.contains_key("client.sound.play.v1"),
        "missing client sound write"
    );
    graph.insert("client.sound.play.v1".into(), vec!["type.Minecraft".into()]);
    graph.insert("client.keys".into(), vec!["type.Minecraft".into()]);
    graph.insert("client.sections".into(), vec!["section.stream".into()]);
    graph.insert(
        "client.leaf_coverage".into(),
        vec!["client.sections".into()],
    );
    graph.insert(
        "client.neighborhood".into(),
        vec!["section.clip".into(), "section.light".into()],
    );
    graph.insert(
        "client.light".into(),
        vec!["client.sections".into(), "section.light".into()],
    );
    graph.insert("server.context".into(), vec![]);
    graph.insert(
        "client.play".into(),
        vec!["server.play".into(), "type.Minecraft".into()],
    );
    graph.insert("server.play".into(), vec!["server.context".into()]);
    graph.insert("server.held_filters".into(), vec!["server.context".into()]);
    graph.insert("server.commands".into(), vec!["server.permissions".into()]);
    graph.insert(
        "server.command_java".into(),
        vec!["server.commands".into(), "server.source_java".into()],
    );
    for method in [
        "chat",
        "player_name",
        "levels",
        "with_level",
        "level_java",
        "source_java",
        "player_context",
        "permissions",
        "online_player",
        "held_item",
        "held_name",
        "flight",
        "game_time",
        "item_name",
        "give_item",
        "config_dir",
    ] {
        graph.insert(format!("server.{method}"), vec!["server.context".into()]);
    }
    graph.insert("server.level".into(), vec!["server.context".into()]);
    for method in ["blocks", "transfers", "biomes", "block_updates"] {
        graph.insert(format!("server.{method}"), vec!["server.level".into()]);
    }
    graph.insert("server.biome_io".into(), vec!["server.transfers".into()]);
    for method in ["snapshot_biomes", "apply_biomes"] {
        graph.insert(format!("server.{method}"), vec!["server.biome_io".into()]);
    }
    graph.insert(
        "server.block_properties".into(),
        vec!["server.blocks".into()],
    );
    graph.insert("server.block_entities".into(), vec!["server.blocks".into()]);
    graph.insert(
        "server.destroy_blocks".into(),
        vec!["server.transfers".into()],
    );
    graph.insert(
        "server.snapshot_points_with_entities".into(),
        vec!["server.transfers".into()],
    );
    graph.insert(
        "server.snapshot_points_into".into(),
        vec!["server.transfers".into()],
    );
    graph.insert(
        "server.transfer_bytes".into(),
        vec!["server.transfers".into()],
    );
    for (suffix, base) in [("", "server.blocks"), ("_into", "server.transfers")] {
        graph.insert(format!("server.apply{suffix}"), vec![base.into()]);
        graph.insert(
            format!("server.snapshot{suffix}"),
            vec![base.into(), "section.clip".into()],
        );
    }
    graph.insert("vulkan.dispatch".into(), vec![]);
    for operation in ["frame", "ray_query", "world", "prepare"] {
        graph.insert(
            format!("vulkan.{operation}"),
            vec!["vulkan.dispatch".into()],
        );
    }
    graph.insert("field.is_empty".into(), vec![]);
    let snapshots = selection.mode == Mode::Full
        || filters
            .values()
            .flatten()
            .any(|filter| filter.snapshot.inventory)
        || selection
            .calls
            .iter()
            .any(|key| key.starts_with("snapshot."));
    for key in STACK_FIELDS {
        let dependencies = if snapshots && key == "field.item" {
            vec!["table.items".to_owned()]
        } else {
            vec![]
        };
        graph.insert(key.to_owned(), dependencies);
    }
    for key in HELPERS {
        let deps = match key.strip_prefix("snapshot.") {
            Some(class) => vec!["field.is_empty".into(), format!("type.{class}")],
            None => vec![],
        };
        graph.insert(key.into(), deps);
    }
    let mut retained = BTreeMap::<String, BTreeSet<String>>::new();
    let mut queue: Vec<_> = if selection.mode == Mode::Full {
        let reason = if selection.calls.contains("full-api") {
            "full-api requested by CLI or Cargo metadata"
        } else if selection.calls.contains("all") {
            "fabric::retain_all() called by Rust code"
        } else {
            "fallback for unresolved calls after discovery"
        };
        graph
            .keys()
            .filter(|key| !key.starts_with("to_java.") && !key.starts_with("from_java."))
            .filter(|key| !matches!(key.as_str(), "section.stream" | "vulkan.dispatch"))
            .filter(|key| !linked_registration(key) || selection.calls.contains(*key))
            .map(|key| (key.clone(), reason.to_owned()))
            .collect()
    } else {
        selection
            .calls
            .iter()
            .map(|key| (key.clone(), "reachable Rust code".to_owned()))
            .collect()
    };
    while let Some((key, reason)) = queue.pop() {
        let deps = graph
            .get(&key)
            .with_context(|| format!("unrecognized Fabric binding {key}"))?;
        let reasons = retained.entry(key.clone()).or_default();
        if reasons.is_empty() {
            queue.extend(deps.iter().map(|dep| (dep.clone(), key.clone())));
        }
        reasons.insert(reason);
    }
    let events: Vec<_> = report
        .events
        .iter()
        .filter(|e| retained.contains_key(&e.key()))
        .cloned()
        .collect();
    let session_join = if retained.contains_key("session.join")
        && !retained.contains_key("event.ClientPlayConnectionEvents.JOIN")
    {
        Some(Box::new(
            report
                .events
                .iter()
                .find(|event| {
                    event.family() == "ClientPlayConnectionEvents" && event.name == "JOIN"
                })
                .context("missing client play JOIN for scoped ticks")?
                .clone(),
        ))
    } else {
        None
    };
    let held_cleanup = if retained.contains_key("server.held_gate") {
        report
            .events
            .iter()
            .filter(|event| {
                event.held_observer_flag().is_some() && !retained.contains_key(&event.key())
            })
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    let decoration_hooks = if retained.contains_key("event.ServerMessageDecoratorEvent.EVENT") {
        report
            .events
            .iter()
            .filter(|event| {
                event.decoration_observer_flag().is_some()
                    && !retained.contains_key(&event.key())
                    && !(retained.contains_key("server.held_gate")
                        && event.held_observer_flag().is_some())
            })
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    Ok(Plan {
        decoration_hooks,
        session_join,
        held_cleanup,
        layout: Layout::new(&events, &filters, retained.contains_key("server.commands"))?,
        filters,
        selection,
        retained,
        events,
    })
}

/// Write a content-addressed directory to avoid different mods or targets
/// overwriting each other's inputs during concurrent Cargo invocations.
pub fn prepare(dir: &Path, selection: &Selection) -> Result<PathBuf> {
    let (api, report) = &*INPUTS;
    let plan = plan(api, report, selection.clone())?;
    let generated = emit::bindings(api, report, &plan, false)?;
    let json = serde_json::to_string(&plan.selection)?;
    let mut options = [
        ("subset", true),
        ("content_food", plan.includes("content.food")),
        ("content_item_use", plan.includes("content.item_use")),
        ("content_creative", plan.includes("content.creative")),
        (
            "content_registry_tables",
            plan.includes("content.registry_tables"),
        ),
        ("content_weathering", plan.includes("content.weathering")),
        ("content_hero_gift", plan.includes("content.hero_gift")),
        ("content_game_event", plan.includes("content.game_event")),
        ("content_fire_read", plan.includes("content.fire_read")),
        ("content_path_read", plan.includes("content.path_read")),
        ("content_static_path", plan.includes("content.static_path")),
        (
            "content_copper_collection",
            plan.includes("content.copper_collection"),
        ),
        (
            "content_game_event_emit",
            plan.includes("content.game_event.emit.v1"),
        ),
        ("content_fire_block", plan.includes("content.fire_block")),
        ("content_flame_block", plan.includes("content.flame_block")),
        ("content_flame_tag", plan.includes("content.flame_tag")),
        ("content_sound", plan.includes("content.sound")),
        ("client_sound", plan.includes("client.sound.play.v1")),
        ("content_fire_tag", plan.includes("content.fire_tag")),
        ("content_fire_odds", plan.includes("content.fire_odds")),
        (
            "content_dynamic_path",
            plan.includes("content.dynamic_path"),
        ),
        ("content_land_path", plan.includes("content.land_path")),
        ("content_oxidation", plan.includes("content.oxidation")),
        ("content_waxing", plan.includes("content.waxing")),
        (
            "content_farmer_compost",
            plan.includes("content.farmer_compost"),
        ),
        (
            "content_creative_tabs",
            plan.includes("content.creative_tabs"),
        ),
        ("content_tab_create", plan.includes("content.tab_create")),
        ("content_tab_edit", plan.includes("content.tab_edit")),
        (
            "content_fluid_fill",
            plan.includes("content.fluids.fill.v1"),
        ),
        (
            "content_fluid_drain",
            plan.includes("content.fluids.drain.v1"),
        ),
        (
            "content_inventory_read",
            plan.includes("content.inventory_read"),
        ),
        (
            "content_inventory_insert",
            plan.includes("content.inventory.insert.v1"),
        ),
        (
            "content_inventory_extract",
            plan.includes("content.inventory.extract.v1"),
        ),
        (
            "content_inventory_move",
            plan.includes("content.inventory.move.v1"),
        ),
        (
            "content_fluid_move",
            plan.includes("content.fluids.move.v1"),
        ),
        (
            "content_resource_read",
            plan.includes("content.resource_read"),
        ),
        ("content_item_store", plan.includes("content.item_store")),
        (
            "content_resource_tank",
            plan.includes("content.resource_tank"),
        ),
        (
            "content_resource_insert",
            plan.includes("content.resources.insert.v1"),
        ),
        (
            "content_resource_extract",
            plan.includes("content.resources.extract.v1"),
        ),
        (
            "content_resource_move",
            plan.includes("content.resources.move.v1"),
        ),
        ("content_fluid_read", plan.includes("content.fluid_read")),
        ("content_fluid_tank", plan.includes("content.fluid_tank")),
        (
            "content_fluid_insert",
            plan.includes("content.fluids.insert.v1"),
        ),
        (
            "content_fluid_extract",
            plan.includes("content.fluids.extract.v1"),
        ),
        (
            "content_custom_fluids",
            plan.includes("content.custom_fluids"),
        ),
        ("content_item_fluids", plan.includes("content.item_fluids")),
        ("content_providers", plan.includes("content.providers")),
        ("content_render_data", plan.includes("content.render_data")),
        ("content_render_read", plan.includes("content.render_read")),
        ("content_biome_read", plan.includes("content.biome_read")),
        (
            "content_block_lookup",
            plan.includes("content.block_lookup"),
        ),
        (
            "content_entity_lookup",
            plan.includes("content.entity_lookup"),
        ),
        (
            "content_block_provider",
            plan.includes("content.block_provider"),
        ),
        (
            "content_block_fallback",
            plan.includes("content.block_fallback"),
        ),
        (
            "content_entity_fallback",
            plan.includes("content.entity_fallback"),
        ),
        (
            "content_entity_provider",
            plan.includes("content.entity_provider"),
        ),
        (
            "content_attachment_observe",
            plan.includes("content.attachments.observe.v1"),
        ),
        ("content_components", plan.includes("content.components")),
        (
            "content_component_read",
            plan.includes("content.component_read"),
        ),
        (
            "content_component_default",
            plan.includes("content.components.default.v1"),
        ),
        (
            "content_component_write",
            plan.includes("content.components.set.v1"),
        ),
        (
            "content_biome_features",
            plan.includes("content.biome_features"),
        ),
        (
            "content_has_placement",
            plan.includes("content.has_placement"),
        ),
        (
            "content_valid_structure",
            plan.includes("content.valid_structure"),
        ),
        (
            "content_biome_spawns",
            plan.includes("content.biome_spawns"),
        ),
        ("content_climate", plan.includes("content.climate")),
        ("content_vegetation", plan.includes("content.vegetation")),
        ("content_biome_ores", plan.includes("content.biome_ores")),
        ("content_attachments", plan.includes("content.attachments")),
        (
            "content_attachment_read",
            plan.includes("content.attachment_read"),
        ),
        (
            "content_attachment_write",
            plan.includes("content.attachments.set.v1"),
        ),
        (
            "content_registry_sync",
            plan.includes("content.registry_sync"),
        ),
        ("content_sync_add", plan.includes("content.sync_add")),
        ("content_sync_remap", plan.includes("content.sync_remap")),
        (
            "content_sync_add_item",
            plan.includes("content.sync_add_item"),
        ),
        (
            "content_sync_add_block",
            plan.includes("content.sync_add_block"),
        ),
        (
            "content_sync_add_fluid",
            plan.includes("content.sync_add_fluid"),
        ),
        (
            "content_sync_add_entity_type",
            plan.includes("content.sync_add_entity_type"),
        ),
        (
            "content_sync_remap_item",
            plan.includes("content.sync_remap_item"),
        ),
        (
            "content_sync_remap_block",
            plan.includes("content.sync_remap_block"),
        ),
        (
            "content_sync_remap_fluid",
            plan.includes("content.sync_remap_fluid"),
        ),
        (
            "content_sync_remap_entity_type",
            plan.includes("content.sync_remap_entity_type"),
        ),
        ("content_tag_item", plan.includes("content.tag_item")),
        ("content_tag_block", plan.includes("content.tag_block")),
        ("content_tag_fluid", plan.includes("content.tag_fluid")),
        (
            "content_tag_entity_type",
            plan.includes("content.tag_entity_type"),
        ),
        ("content_tag_biome", plan.includes("content.tag_biome")),
        (
            "content_tag_enchantment",
            plan.includes("content.tag_enchantment"),
        ),
        ("content_tag_potion", plan.includes("content.tag_potion")),
        (
            "content_tag_structure",
            plan.includes("content.tag_structure"),
        ),
        ("protocol_install", plan.includes("protocol.install")),
        ("protocol_register", plan.includes("protocol.register")),
        ("protocol_order", plan.includes("protocol.order")),
        ("protocol_version", plan.includes("protocol.version")),
        ("protocol_remote", plan.includes("protocol.remote")),
        ("protocol_get", plan.includes("protocol.get")),
        ("protocol_all", plan.includes("protocol.all")),
        ("content_server_data", plan.includes("content.server_data")),
        ("content_rules", plan.includes("content.rules")),
        ("content_rule_read", plan.includes("content.rule_read")),
        ("content_rule_write", plan.includes("content.rules.set.v1")),
        ("content_rule_change", plan.includes("content.rule_change")),
        ("content_menus", plan.includes("content.menus")),
        ("content_menu_open", plan.includes("content.menus.open.v1")),
        (
            "content_menu_payload",
            plan.includes("content.menu_payload"),
        ),
        ("content_menu_slot", plan.includes("content.menu_slot")),
        ("content_blocks", plan.includes("content.blocks")),
        (
            "content_block_entity",
            plan.includes("content.block_entity"),
        ),
        (
            "content_block_switch",
            plan.includes("content.blocks.switch.v1"),
        ),
        ("content_block_tick", plan.includes("content.block_tick")),
        ("content_block_use", plan.includes("content.block_use")),
        ("content_block_item", plan.includes("content.block_item")),
        (
            "content_builtin_packs",
            plan.includes("content.builtin_packs"),
        ),
        ("content_datagen", plan.includes("content.datagen")),
        ("content_data", plan.includes("content.data")),
        ("content_items", plan.includes("content.items")),
        ("content_mobs", plan.includes("content.mobs")),
        (
            "content_attribute_base",
            plan.includes("content.attributes.base.v1"),
        ),
        (
            "content_attribute_add",
            plan.includes("content.attributes.transient.v1"),
        ),
        (
            "content_attribute_remove",
            plan.includes("content.attributes.remove.v1"),
        ),
        (
            "content_mob_attributes",
            plan.includes("content.mob_attributes"),
        ),
        ("content_mob_goals", plan.includes("content.mob_goals")),
        (
            "content_mob_predicate",
            plan.includes("content.mob_predicate"),
        ),
        ("content_mob_spawn", plan.includes("content.mob_spawn")),
        ("content_mob_render", plan.includes("content.mob_render")),
        (
            "content_mob_animation",
            plan.includes("content.mob_animation"),
        ),
        ("content_mob_layers", plan.includes("content.mob_layers")),
        ("content_spawn_egg", plan.includes("content.spawn_egg")),
        (
            "client_key_click",
            plan.includes("client.keys.consume_click.v1"),
        ),
        ("client_keys", plan.includes("client.keys")),
        ("client_options", plan.includes("client.options")),
        ("client_startup", plan.includes("client.startup")),
        ("client_sections", plan.includes("client.sections")),
        ("client_light", plan.includes("client.light")),
        (
            "client_leaf_coverage",
            plan.includes("client.leaf_coverage"),
        ),
        ("client_neighborhood", plan.includes("client.neighborhood")),
        ("commands", plan.includes("server.commands")),
        ("client_play", plan.includes("client.play")),
        ("server_play", plan.includes("server.play")),
        ("server_chat", plan.includes("server.chat")),
        ("server_player_name", plan.includes("server.player_name")),
        ("server_levels", plan.includes("server.levels")),
        ("server_with_level", plan.includes("server.with_level")),
        ("server_level_java", plan.includes("server.level_java")),
        ("server_source_java", plan.includes("server.source_java")),
        ("server_command_java", plan.includes("server.command_java")),
        (
            "server_player_context",
            plan.includes("server.player_context"),
        ),
        ("server_permissions", plan.includes("server.permissions")),
        (
            "server_online_player",
            plan.includes("server.online_player"),
        ),
        ("server_held_item", plan.includes("server.held_item")),
        ("server_held_filters", plan.includes("server.held_filters")),
        ("server_held_name", plan.includes("server.held_name")),
        ("server_flight", plan.includes("server.flight")),
        ("server_game_time", plan.includes("server.game_time")),
        ("server_item_name", plan.includes("server.item_name")),
        ("server_give_item", plan.includes("server.give_item")),
        ("server_config_dir", plan.includes("server.config_dir")),
        ("server_biomes", plan.includes("server.biomes")),
        (
            "server_snapshot_biomes",
            plan.includes("server.snapshot_biomes"),
        ),
        ("server_apply_biomes", plan.includes("server.apply_biomes")),
        ("server_blocks", plan.includes("server.blocks")),
        (
            "server_block_updates",
            plan.includes("server.block_updates"),
        ),
        (
            "server_block_properties",
            plan.includes("server.block_properties"),
        ),
        ("server_entities", plan.includes("server.block_entities")),
        (
            "server_destroy_blocks",
            plan.includes("server.destroy_blocks"),
        ),
        (
            "server_snapshot_points_with_entities",
            plan.includes("server.snapshot_points_with_entities"),
        ),
        ("server_snapshot", plan.includes("server.snapshot")),
        ("server_apply", plan.includes("server.apply")),
        (
            "server_snapshot_into",
            plan.includes("server.snapshot_into"),
        ),
        ("server_apply_into", plan.includes("server.apply_into")),
        (
            "server_snapshot_points_into",
            plan.includes("server.snapshot_points_into"),
        ),
        ("probe", plan.probing()),
        ("vulkan", plan.includes("vulkan.dispatch")),
        ("frame", plan.includes("vulkan.frame")),
        ("world", plan.includes("vulkan.world")),
        ("prepare", plan.includes("vulkan.prepare")),
        ("ray_query", plan.includes("vulkan.ray_query")),
        ("facade", !plan.full()),
        (
            "screens",
            plan.retained.keys().any(|s| s.starts_with("screen.")),
        ),
        ("items", plan.includes("table.items")),
        ("blocks", plan.includes("table.blocks")),
        ("inventory", plan.includes("snapshot.Inventory")),
        ("stack", plan.includes("snapshot.ItemStack")),
    ]
    .into_iter()
    .filter_map(|(key, active)| active.then_some(key))
    .collect::<Vec<_>>()
    .join(" ");
    if !plan.full() {
        for key in plan.retained.keys().filter(|k| {
            k.starts_with("method.") || k.starts_with("type.") || k.starts_with("field.")
        }) {
            options.push(' ');
            options.push_str(key);
        }
    }
    let mut hash = Sha256::new();
    for blob in [&generated, &json, &options] {
        hash.update(blob.as_bytes());
    }
    let path = dir.join(&HEXLOWER.encode(&hash.finalize())[..20]);
    fs::create_dir_all(&path)?;
    crate::write_checked(
        &[
            (path.join("bindings.rs"), &generated),
            (path.join("selection.json"), &json),
            (path.join("options"), &options),
            (
                path.join("report.json"),
                &serde_json::to_string_pretty(&plan)?,
            ),
        ],
        false,
    )?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_report_destination_preserves_previous_binding_outputs() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let selection = Selection::new(Mode::Selected, BTreeSet::new());
        let path = prepare(dir.path(), &selection)?;
        let rust = path.join("bindings.rs");
        let original = fs::read(&rust)?;
        fs::write(&rust, b"existing")?;
        let report = path.join("report.json");
        fs::remove_file(&report)?;
        fs::create_dir(&report)?;
        assert!(prepare(dir.path(), &selection).is_err());
        assert_eq!(fs::read(&rust)?, b"existing");
        fs::remove_dir(&report)?;
        prepare(dir.path(), &selection)?;
        assert_eq!(fs::read(&rust)?, original);
        Ok(())
    }

    fn select(calls: &[&str]) -> Result<Plan> {
        Selection::new(
            Mode::Selected,
            calls.iter().copied().map(str::to_owned).collect(),
        )
        .plan()
    }

    #[test]
    fn transfer_selection_separates_families_and_mutations() -> Result<()> {
        let read = select(&["content.inventory_read"])?;
        assert!(read.includes("content.transfer_api") && read.includes("content.storage_read"));
        assert!(!read.includes("content.fluid_access") && !read.includes("content.storage_write"));
        let slotted = select(&["content.item_store"])?;
        assert!(
            slotted.includes("content.block_entity") && slotted.includes("content.transfer_api")
        );
        assert!(
            !slotted.includes("content.storage_access")
                && !slotted.includes("content.resource_lookup")
        );
        assert!(!read.includes("content.item_store"));
        let provider = select(&["content.resource_tank"])?;
        assert!(
            provider.includes("content.resource_lookup")
                && provider.includes("content.block_entity")
        );
        assert!(
            !provider.includes("content.storage_access")
                && !provider.includes("content.fluid_tank")
        );
        let resource = select(&["content.resource_read"])?;
        assert!(
            resource.includes("content.resource_lookup")
                && resource.includes("content.storage_read")
        );
        assert!(
            !resource.includes("content.storage_write")
                && !resource.includes("content.block_entity")
        );
        for family in ["inventory", "fluids", "resources"] {
            let key = format!("content.{family}.move.v1");
            let plan = select(&[&key])?;
            assert!(
                plan.includes("content.storage.move.v1") && plan.includes("content.storage_write")
            );
            assert!(
                !plan.includes("content.storage_insert")
                    && !plan.includes("content.storage_extract")
            );
            assert!(!plan.includes("content.storage_read"));
            assert_eq!(
                plan.includes("content.inventory_access"),
                family == "inventory"
            );
            assert_eq!(
                plan.includes("content.resource_lookup"),
                family == "resources"
            );
            assert_eq!(plan.includes("content.fluid_access"), family == "fluids");
        }
        for key in ["content.fluids.fill.v1", "content.fluids.drain.v1"] {
            let plan = select(&[key])?;
            assert!(
                plan.includes("content.storage_hand") && plan.includes("content.storage.move.v1")
            );
            assert!(
                !plan.includes("content.storage_write") && !plan.includes("content.storage_read")
            );
            assert!(
                !plan.includes("content.item_fluids") && !plan.includes("content.inventory_access")
            );
        }
        assert!(!select(&[])?.includes("content.transfer_api"));
        Ok(())
    }

    #[test]
    fn descriptors_preserve_binary_names_and_reject_source_names() {
        let api = projection();
        for class in api.classes.values() {
            let descriptor = format!("L{};", class.java.replace('.', "/"));
            assert!(class.matches_descriptor(&descriptor));
            assert!(!class.matches_descriptor(&format!("[{descriptor}")));
            if class.java.contains('.') {
                assert!(!class.matches_descriptor(&format!("L{};", class.java)));
            }
        }
    }

    #[test]
    fn server_exports_only_include_selected_services_after_discovery() -> Result<()> {
        let probe = Selection::new(Mode::Probe, Default::default()).plan()?;
        for (plan, commands, play) in [
            (probe, true, true),
            (
                select(&["event.ServerTickEvents.END_SERVER_TICK"])?,
                false,
                false,
            ),
            (select(&["server.commands"])?, true, false),
            (select(&["server.play"])?, false, true),
            (select(&["server.commands", "server.play"])?, true, true),
        ] {
            let source = crate::events::export(&plan).to_string();
            assert_eq!(source.contains("fn command"), commands);
            assert_eq!(source.contains("fn play"), play);
        }
        Ok(())
    }

    #[test]
    fn server_revisions_require_both_services_and_server_capable_events() -> Result<()> {
        let tick = "event.ServerTickEvents.END_SERVER_TICK";
        assert!(!select(&[tick])?.server_revisions());
        for service in ["server.commands", "server.play"] {
            assert!(!select(&[service])?.server_revisions());
            assert!(!select(&[service, "filter.38.player.snapshot_8"])?.server_revisions());
            assert!(!select(&[service, "filter.38.player.session_pending_8"])?.server_revisions());
            assert!(select(&[service, tick])?.server_revisions());
            assert!(select(&[service, "filter.109.server.main"])?.server_revisions());
        }
        assert!(select(&["server.commands", "server.play", tick])?.server_revisions());
        Ok(())
    }

    #[test]
    fn rendering_fields_share_two_canonical_callbacks() -> Result<()> {
        let all = crate::events();
        let render: Vec<_> = all
            .iter()
            .filter(|e| e.module == "fabric-rendering-v1")
            .collect();
        assert_eq!(render.len(), 20);
        assert_eq!(render.iter().flat_map(|e| e.owners()).count(), 22);
        let empty = select(&["event.ServerTickEvents.END_SERVER_TICK"])?;
        assert!(
            !empty
                .events
                .iter()
                .any(|e| e.module == "fabric-rendering-v1")
        );
        assert!(!empty.includes("type.ClientTooltipComponent"));
        for event in render {
            assert!(event.client);
            let key = event.key();
            let plan = select(&[&key])?;
            let [single] = plan.events.as_slice() else {
                panic!("unexpected callback selection")
            };
            assert_eq!(single.id, event.id);
            let adapter = crate::adapter(single, plan.layout);
            assert_eq!(adapter.matches(".register(").count(), 1);
            assert_eq!(adapter.matches("fire(").count(), 1);
            assert_eq!(
                adapter.contains("isSameThread()"),
                !event.loading_callback()
            );
            assert_eq!(
                adapter.contains("Integer.MIN_VALUE"),
                event.loading_callback()
            );
            assert_eq!(
                plan.includes("type.ClientTooltipComponent"),
                event.behavior == crate::Behavior::FirstTooltip
            );
            if let Some(alias) = &event.alias_owner {
                let alternate = crate::lookup(&format!("{alias}.{}", event.name))?;
                assert_eq!(alternate.len(), 1);
                assert_eq!(alternate[0].key, key);
                assert!(alternate[0].rust.contains("::LevelRenderEvents::"));
                let mixed = select(&[&alternate[0].key, &key])?;
                assert_eq!(mixed.adapter_events().count(), 1);
                assert!(adapter.contains(".LevelExtractionEvents."));
                assert!(!adapter.contains(".LevelRenderEvents."));
            }
        }
        Ok(())
    }

    #[test]
    fn network_delivery_is_independent_of_environment_and_signature() -> Result<()> {
        for (family, name) in [
            ("ClientConfigurationConnectionEvents", "INIT"),
            ("ClientConfigurationConnectionEvents", "START"),
            ("ClientConfigurationConnectionEvents", "DISCONNECT"),
            ("ClientPlayConnectionEvents", "DISCONNECT"),
            ("ServerConfigurationConnectionEvents", "BEFORE_CONFIGURE"),
            ("ServerConfigurationConnectionEvents", "CONFIGURE"),
            ("ServerConfigurationConnectionEvents", "DISCONNECT"),
            ("ServerPlayConnectionEvents", "DISCONNECT"),
        ] {
            let plan = select(&[&format!("event.{family}.{name}")])?;
            let [event] = plan.events.as_slice() else {
                panic!("unrelated event selected")
            };
            assert_eq!(event.client, family.starts_with("Client"));
            assert!(event.network_delivery());
            let adapter = crate::adapter(event, plan.layout);
            assert!(adapter.contains("a1.isSameThread()") && adapter.contains("Integer.MIN_VALUE"));
        }
        for key in [
            "event.ClientPlayConnectionEvents.INIT",
            "event.ClientPlayConnectionEvents.JOIN",
            "event.ClientConfigurationConnectionEvents.COMPLETE",
        ] {
            let local = select(&[key])?;
            assert!(!local.events[0].network_delivery());
            assert!(!crate::adapter(&local.events[0], local.layout).contains("isSameThread"));
        }
        Ok(())
    }

    #[test]
    fn custom_spawn_rules_only_select_the_spawn_bridge() -> Result<()> {
        let plan = select(&["content.mob_predicate"])?;
        assert!(plan.includes("content.mob_spawn") && plan.includes("content.mobs"));
        assert!(!plan.includes("content.mob_goals") && !plan.includes("content.mob_render"));
        assert!(!select(&["content.mob_spawn"])?.includes("content.mob_predicate"));
        Ok(())
    }

    #[test]
    fn spawning_and_rendering_only_depend_on_the_mob_registration() -> Result<()> {
        for option in ["content.mob_animation", "content.mob_layers"] {
            assert!(select(&[option])?.includes("content.mob_render"));
            assert!(!select(&["content.mob_render"])?.includes(option));
        }
        for (root, unrelated) in [
            ("content.mob_spawn", "content.mob_render"),
            ("content.mob_goals", "content.mob_attributes"),
            ("content.mob_attributes", "content.mob_goals"),
            ("content.mob_render", "content.mob_spawn"),
            ("content.mob_animation", "content.mob_layers"),
            ("content.mob_layers", "content.mob_animation"),
        ] {
            let selected = select(&[root])?;
            assert!(selected.includes("content.mobs"));
            assert!(!selected.includes(unrelated) && !selected.includes("content.items"));
            assert!(selected.events.is_empty());
            assert!(!select(&["content.mobs"])?.includes(root));
            assert!(
                !Selection::new(Mode::Full, Default::default())
                    .plan()?
                    .includes(root)
            );
        }
        Ok(())
    }

    #[test]
    fn live_attributes_are_independent_of_mob_registration() -> Result<()> {
        let modify = "event.FabricDefaultAttributeRegistry.MODIFY";
        let base = "content.attributes.base.v1";
        let builder = "content.attributes.builder.v1";
        let live = "content.attribute_instances";
        let add = "content.attributes.transient.v1";
        let remove = "content.attributes.remove.v1";
        for key in [
            modify,
            "content.mob_attributes",
            "content.mobs",
            "type.LivingEntity",
        ] {
            let disabled = select(&[key])?;
            assert!(
                !disabled.includes(base) && !disabled.includes(builder) && !disabled.includes(live)
            );
        }
        let defaults = select(&[modify, base])?;
        assert_eq!(defaults.events.len(), 1);
        assert!(defaults.includes(builder) && defaults.has_type("DefaultAttributeContext"));
        assert!(!defaults.includes(live) && !defaults.includes("content.mobs"));
        for key in [add, remove] {
            let one = select(&[key])?;
            assert!(one.events.is_empty() && one.includes(live));
            assert_ne!(one.includes(add), one.includes(remove));
            assert!(
                !one.includes(base)
                    && !one.includes("content.mobs")
                    && !one.includes("content.attachments")
            );
        }
        Ok(())
    }

    #[test]
    fn component_defaults_select_only_the_builder_and_live_context() -> Result<()> {
        let defaults = "content.components.default.v1";
        let builder = "content.components.builder.v1";
        let modify = "event.DefaultItemComponentEvents.MODIFY";
        for other in [
            modify,
            "content.components",
            "content.component_read",
            "content.components.set.v1",
        ] {
            let without = select(&[other])?;
            assert!(!without.includes(defaults) && !without.includes(builder));
        }
        let alone = select(&[defaults])?;
        assert!(alone.events.is_empty() && alone.includes("content.components"));
        assert!(alone.includes(builder) && alone.has_type("ItemComponentContext"));
        let with_event = select(&[defaults, modify])?;
        assert_eq!(with_event.events.len(), 1);
        assert!(!with_event.has_type("Player") && !with_event.has_type("ItemStack"));
        assert!(
            !with_event.includes("content.items")
                && !with_event.includes("content.component_access")
        );
        assert!(!with_event.includes("content.components.dirty.v1"));
        Ok(())
    }

    #[test]
    fn item_component_reads_do_not_install_player_inventory_writes() -> Result<()> {
        let component = "content.components";
        let read = "content.component_read";
        let write = "content.components.set.v1";
        let dirty = "content.components.dirty.v1";
        for mode in [Mode::Selected, Mode::Full] {
            assert!(
                !Selection::new(mode, Default::default())
                    .plan()?
                    .includes(component)
            );
        }
        assert!(!select(&[component])?.includes("content.component_access"));
        let reader = select(&[read])?;
        assert!(reader.includes(component) && reader.includes("type.ItemStack"));
        assert!(!reader.includes(write) && !reader.includes(dirty));
        let writer = select(&[write])?;
        assert!(
            writer.includes(component) && writer.includes("type.Player") && writer.includes(dirty)
        );
        assert!(!writer.includes(read) && !writer.includes("content.attachments"));
        assert!(!writer.includes("content.items"));
        Ok(())
    }

    #[test]
    fn attachment_read_and_write_are_separate_owner_thread_capabilities() -> Result<()> {
        for mode in [Mode::Selected, Mode::Full] {
            let plain = Selection::new(mode, Default::default()).plan()?;
            assert!(!plain.includes("content.attachments"));
        }
        let registration = select(&["content.attachments"])?;
        assert!(!registration.includes("content.attachment_access"));
        let read = "content.attachment_read";
        let write = "content.attachments.set.v1";
        let observe = "content.attachments.observe.v1";
        let watch = select(&[observe])?;
        assert!(!registration.includes(observe));
        assert!(
            watch.includes("content.attachment_access") && watch.includes("content.attachments")
        );
        assert!(!watch.includes(read) && !watch.includes(write));
        assert!(watch.events.is_empty());
        assert!(!select(&[read, write])?.includes(observe));
        for (use_key, unused) in [(read, write), (write, read)] {
            let access = select(&[use_key])?;
            assert!(
                access.includes("content.attachments")
                    && access.includes("content.attachment_access")
            );
            assert!(!access.includes(unused));
            assert!(!access.includes("content.mobs") && !access.includes("content.items"));
            assert!(!access.snapshots() && access.events.is_empty());
        }
        Ok(())
    }

    #[test]
    fn game_event_emission_needs_no_registrations_or_snapshots() -> Result<()> {
        let write = "content.game_event.emit.v1";
        let emit = select(&[write])?;
        assert!(emit.includes(write));
        assert!(!emit.includes("content.registry_tables") && !emit.includes("content.game_event"));
        assert!(!emit.includes("content.blocks") && !emit.includes("content.lookups"));
        assert!(emit.events.is_empty() && !emit.snapshots());
        let register = select(&["content.game_event"])?;
        assert!(register.includes("content.registry_tables") && !register.includes(write));
        let combined = select(&[write, "content.game_event"])?;
        assert!(combined.includes(write) && combined.includes("content.registry_tables"));
        Ok(())
    }

    #[test]
    fn custom_fire_is_distinct_from_default_and_uses_only_selected_targets() -> Result<()> {
        let fire = select(&["content.fire_block"])?;
        assert!(fire.includes("content.blocks") && !fire.includes("content.registry_tables"));
        for feature in ["content.flame_block", "content.flame_tag"] {
            let plan = select(&[feature])?;
            for key in [
                "content.fire_block",
                "content.registry_tables",
                "content.blocks",
            ] {
                assert!(plan.includes(key));
            }
            for key in [
                "content.fire_tag",
                "content.fire_odds",
                "content.flame_block",
                "content.flame_tag",
                "content.tag_block",
            ] {
                assert_eq!(plan.includes(key), key == feature);
            }
        }
        Ok(())
    }

    #[test]
    fn sound_playback_does_not_force_registration() -> Result<()> {
        let key = "client.sound.play.v1";
        for mode in [Mode::Selected, Mode::Full] {
            let plan = Selection::new(mode, Default::default()).plan()?;
            assert!(!plan.includes(key) && !plan.includes("content.sound"));
        }
        let play = select(&[key])?;
        assert!(!play.includes("content.registry_tables") && play.has_type("Minecraft"));
        let common = select(&["content.sound"])?;
        assert!(!common.includes(key) && !common.has_type("Minecraft"));
        assert!(common.includes("content.registry_tables"));
        Ok(())
    }

    #[test]
    fn lookup_fallbacks_do_not_require_local_content() -> Result<()> {
        for (key, other) in [
            ("content.block_fallback", "content.entity_fallback"),
            ("content.entity_fallback", "content.block_fallback"),
        ] {
            let plan = select(&[key])?;
            assert!(plan.includes("content.providers") && plan.includes("content.lookups"));
            assert!(plan.has_type("Direction"));
            for absent in [
                other,
                "content.block_provider",
                "content.entity_provider",
                "content.lookup_read",
                "content.mobs",
                "content.blocks",
                "table.blocks",
            ] {
                assert!(!plan.includes(absent), "{absent}");
            }
            for only in [
                "content.block_provider",
                "content.entity_provider",
                "content.block_lookup",
                "content.entity_lookup",
            ] {
                assert!(!select(&[only])?.includes(key));
            }
            assert!(
                !Selection::new(Mode::Full, Default::default())
                    .plan()?
                    .includes(key)
            );
        }
        Ok(())
    }

    #[test]
    fn food_selects_only_the_item_writer() -> Result<()> {
        let plan = select(&["content.food"])?;
        assert!(plan.includes("content.items") && plan.includes("content.food"));
        for key in [
            "content.item_use",
            "table.items",
            "content.creative",
            "content.blocks",
            "content.spawn_egg",
        ] {
            assert!(!plan.includes(key));
        }
        assert!(!plan.snapshots() && plan.events.is_empty());
        assert!(!select(&["content.items"])?.includes("content.food"));
        assert!(
            !Selection::new(Mode::Full, Default::default())
                .plan()?
                .includes("content.food")
        );
        Ok(())
    }

    #[test]
    fn registry_tables_select_only_the_requested_operations() -> Result<()> {
        let features = [
            "content.sound",
            "content.fire_tag",
            "content.fire_odds",
            "content.hero_gift",
            "content.game_event",
            "content.static_path",
            "content.copper_collection",
            "content.dynamic_path",
            "content.land_path",
            "content.oxidation",
            "content.waxing",
            "content.farmer_compost",
        ];
        for mode in [Mode::Selected, Mode::Full] {
            let plan = Selection::new(mode, Default::default()).plan()?;
            assert!(
                !plan.includes("content.registry_tables") && !plan.includes("content.weathering")
            );
        }
        for key in features {
            let plan = select(&[key])?;
            assert!(plan.includes("content.registry_tables"));
            assert_eq!(
                plan.includes("content.path_kinds"),
                matches!(
                    key,
                    "content.land_path" | "content.dynamic_path" | "content.static_path"
                )
            );
            for other in features {
                assert_eq!(plan.includes(other), key == other);
            }
            assert!(!plan.includes("content.items") && !plan.includes("content.blocks"));
            assert!(
                !plan.includes("content.weathering") && !plan.snapshots() && plan.events.is_empty()
            );
        }
        let plan = select(&["content.weathering"])?;
        assert!(plan.includes("content.blocks") && !plan.includes("content.registry_tables"));
        Ok(())
    }

    #[test]
    fn tab_declarations_do_not_force_items_or_snapshots() -> Result<()> {
        for mode in [Mode::Selected, Mode::Full] {
            let plan = Selection::new(mode, Default::default()).plan()?;
            assert!(!plan.includes("content.creative_tabs"));
        }
        for key in ["content.tab_create", "content.tab_edit"] {
            let plan = select(&[key])?;
            assert!(plan.includes("content.creative_tabs"));
            assert_eq!(
                plan.includes("content.tab_create"),
                key == "content.tab_create"
            );
            assert_eq!(plan.includes("content.tab_edit"), key == "content.tab_edit");
            assert!(!plan.includes("content.items") && !plan.includes("content.creative"));
            assert!(!plan.includes("table.items") && !plan.snapshots() && plan.events.is_empty());
        }
        let legacy = select(&["content.creative"])?;
        assert!(legacy.includes("content.items") && !legacy.includes("content.creative_tabs"));
        let combined = select(&["content.creative", "content.tab_edit"])?;
        assert!(combined.includes("content.items") && combined.includes("content.creative_tabs"));
        assert!(!combined.includes("content.tab_create"));
        Ok(())
    }

    #[test]
    fn registry_factories_are_keyed_and_do_not_initialize_tables() -> Result<()> {
        for mode in [Mode::Selected, Mode::Full] {
            let plan = Selection::new(mode, Default::default()).plan()?;
            assert!(!plan.includes("content.registry_sync"));
            assert!(REGISTRY_SYNC_KEYS.iter().all(|key| !plan.includes(key)));
        }
        for key in REGISTRY_SYNC_KEYS {
            let plan = select(&[key])?;
            assert!(plan.includes("content.registry_sync"));
            for factory in ["content.sync_add", "content.sync_remap"] {
                assert_eq!(plan.includes(factory), key.starts_with(factory));
            }
            for other in REGISTRY_SYNC_KEYS {
                assert_eq!(plan.includes(other), key == other);
            }
            assert!(!plan.snapshots() && plan.events.is_empty());
            for unused in [
                "content.tag_access",
                "content.items",
                "content.blocks",
                "table.items",
                "table.blocks",
            ] {
                assert!(!plan.includes(unused));
            }
        }
        Ok(())
    }

    #[test]
    fn tag_registry_access_requires_a_linked_membership_read() -> Result<()> {
        for mode in [Mode::Selected, Mode::Full] {
            let plan = Selection::new(mode, Default::default()).plan()?;
            assert!(!plan.includes("content.tag_access"));
            assert!(TAG_KEYS.iter().all(|key| !plan.includes(key)));
        }
        for key in TAG_KEYS {
            let plan = select(&[key])?;
            assert!(plan.includes("content.tag_access"));
            for other in TAG_KEYS {
                assert_eq!(plan.includes(other), key == other);
            }
            assert!(!plan.snapshots() && plan.events.is_empty());
            for unused in [
                "table.items",
                "table.blocks",
                "content.items",
                "content.blocks",
                "content.rules",
            ] {
                assert!(!plan.includes(unused));
            }
        }
        Ok(())
    }

    #[test]
    fn protocol_calls_keep_only_their_own_connection_accessors() -> Result<()> {
        for mode in [Mode::Selected, Mode::Full] {
            let project = |keys: &[&str]| {
                Selection::new(mode, keys.iter().map(|key| (*key).to_owned()).collect()).plan()
            };
            assert!(!project(&[])?.includes("protocol.api"));
            for (key, deps) in [
                ("version", vec![]),
                ("get", vec!["local", "rows"]),
                ("all", vec!["local", "rows"]),
                ("remote", vec!["rows"]),
                ("register", vec!["install"]),
                ("order", vec!["install"]),
            ] {
                let plan = project(&[&format!("protocol.{key}")])?;
                assert!(plan.includes("protocol.api"));
                for other in [
                    "version", "register", "order", "get", "all", "remote", "rows", "local",
                    "install",
                ] {
                    assert_eq!(
                        plan.includes(&format!("protocol.{other}")),
                        key == other || deps.contains(&other),
                        "{key} should select its own helpers, checking {other}"
                    );
                }
                if mode == Mode::Selected {
                    assert!(plan.events.is_empty());
                }
            }
        }
        Ok(())
    }

    #[test]
    fn server_data_reuses_exact_owner_events_only_when_selected() -> Result<()> {
        let read = "content.server_data";
        for mode in [Mode::Full, Mode::Selected] {
            let plain = Selection::new(mode, Default::default()).plan()?;
            assert!(!plain.includes(read));
        }
        let plan = select(&[read])?;
        assert_eq!(plan.events.len(), 3);
        for key in ["SERVER_STARTING", "END_DATA_PACK_RELOAD", "SERVER_STOPPED"] {
            let event = format!("event.ServerLifecycleEvents.{key}");
            assert!(plan.includes(&event));
            assert!(!select(&[&event])?.includes(read));
        }
        assert!(!plan.includes("content.rules") && !plan.includes("content.items"));
        Ok(())
    }

    #[test]
    fn game_rule_reads_writes_and_listeners_are_selected_independently() -> Result<()> {
        for mode in [Mode::Selected, Mode::Full] {
            let plain = Selection::new(mode, Default::default()).plan()?;
            assert!(!plain.includes("content.rules"));
        }
        let keys = [
            "content.rule_read",
            "content.rules.set.v1",
            "content.rule_change",
        ];
        for key in ["content.rules", keys[0], keys[1], keys[2]] {
            let plan = select(&[key])?;
            assert!(plan.includes("content.rules"));
            for candidate in keys {
                assert_eq!(plan.includes(candidate), candidate == key);
            }
            assert_eq!(
                plan.includes("content.rule_access"),
                matches!(key, "content.rule_read" | "content.rules.set.v1")
            );
            assert!(!plan.includes("content.items") && !plan.includes("content.attachments"));
            assert!(!plan.snapshots() && plan.events.is_empty());
        }
        Ok(())
    }

    #[test]
    fn menus_only_select_owned_mutations_and_stack_readers_on_demand() -> Result<()> {
        let register = select(&["content.menus"])?;
        for key in [
            "content.items",
            "content.menus.open.v1",
            "content.menu_current",
            "snapshot.ItemStack",
            "table.items",
        ] {
            assert!(!register.includes(key));
        }
        let open = select(&["content.menus.open.v1"])?;
        assert!(
            open.includes("content.menus")
                && open.has_type("ServerPlayer")
                && open.has_type("Player")
        );
        assert!(!open.includes("content.menu_current") && !open.includes("table.items"));
        let payload = select(&["content.menu_payload"])?;
        assert!(
            payload.includes("content.menu_current")
                && !payload.includes("content.menus.open.v1")
                && !payload.snapshots()
        );
        let slots = select(&["content.menu_slot", "field.count"])?;
        assert!(
            slots.includes("content.menus")
                && slots.includes("content.menu_current")
                && slots.has_type("ItemStack")
                && slots.snapshots()
        );
        assert!(
            !slots.includes("content.menus.open.v1")
                && !slots.includes("table.items")
                && !slots.includes("snapshot.Inventory")
        );
        let full = Selection::new(Mode::Full, Default::default()).plan()?;
        assert!(!full.includes("content.menus"));
        Ok(())
    }

    #[test]
    fn table_reads_are_independent_of_static_registration() -> Result<()> {
        let choices = ["content.path_read", "content.fire_read"];
        for key in choices {
            let plan = select(&[key])?;
            for candidate in choices {
                assert_eq!(plan.includes(candidate), candidate == key);
            }
            assert!(plan.includes("content.table_read"));
            for root in [
                "content.registry_tables",
                "content.dynamic_path",
                "content.block_use",
                "content.getter",
                "table.blocks",
            ] {
                assert!(!plan.includes(root));
            }
        }
        for plan in [
            Selection::new(Mode::Full, Default::default()).plan()?,
            select(&[
                "content.land_path",
                "content.dynamic_path",
                "content.fire_tag",
                "content.flame_block",
            ])?,
        ] {
            assert!(!plan.includes("content.table_read"));
        }
        Ok(())
    }

    #[test]
    fn render_data_providers_and_view_reads_are_independent() -> Result<()> {
        let keys = [
            "content.render_data",
            "content.render_read",
            "content.biome_read",
        ];
        for key in keys {
            let plan = select(&[key])?;
            for candidate in keys {
                assert_eq!(plan.includes(candidate), key == candidate);
            }
            assert_eq!(
                plan.includes("content.block_entity"),
                key == "content.render_data"
            );
            assert_eq!(
                plan.includes("content.getter"),
                key != "content.render_data"
            );
            assert!(!plan.includes("content.lookup_read") && !plan.includes("content.block_tick"));
            assert!(!plan.includes("content.item_store") && !plan.includes("table.blocks"));
            assert!(
                !Selection::new(Mode::Full, Default::default())
                    .plan()?
                    .includes(key)
            );
        }
        assert!(!select(&["content.block_entity"])?.includes("content.render_data"));
        Ok(())
    }

    #[test]
    fn block_entity_and_ticker_are_selected_separately() -> Result<()> {
        let linked = select(&["content.block_tick"])?;
        assert!(linked.includes("content.blocks") && linked.includes("content.block_entity"));
        for key in [
            "content.items",
            "content.block_use",
            "content.mobs",
            "table.blocks",
            "type.Player",
        ] {
            assert!(!linked.includes(key));
        }
        assert!(!select(&["content.blocks"])?.includes("content.block_entity"));
        assert!(!select(&["content.block_entity"])?.includes("content.block_tick"));
        Ok(())
    }

    #[test]
    fn switching_uses_only_a_value_snapshot_and_its_own_registration() -> Result<()> {
        let key = "content.blocks.switch.v1";
        let linked = select(&[key])?;
        assert!(linked.includes("content.blocks"));
        assert!(linked.includes("type.Direction"));
        for other in [
            "content.block_use",
            "content.block_entity",
            "content.items",
            "type.Player",
            "type.Level",
        ] {
            assert!(!linked.includes(other));
        }
        assert!(!select(&["content.blocks"])?.includes(key));
        Ok(())
    }

    #[test]
    fn block_use_selects_live_arguments_without_items() -> Result<()> {
        let linked = select(&["content.block_use"])?;
        for key in [
            "content.blocks",
            "type.Player",
            "type.Level",
            "type.BlockPos",
            "type.InteractionResult",
        ] {
            assert!(linked.includes(key));
        }
        assert!(!linked.includes("content.items") && !linked.includes("content.item_use"));
        assert!(!select(&["content.blocks"])?.includes("content.block_use"));
        assert!(!select(&["content.block_item"])?.includes("content.block_use"));
        Ok(())
    }

    #[test]
    fn block_items_link_both_registries_but_plain_blocks_do_not() -> Result<()> {
        let blocks = select(&["content.blocks"])?;
        assert!(blocks.includes("content.blocks"));
        for unrelated in [
            "content.block_item",
            "content.items",
            "content.mobs",
            "table.blocks",
            "content.creative",
        ] {
            assert!(!blocks.includes(unrelated));
        }
        let pair = select(&["content.block_item"])?;
        assert!(pair.includes("content.items") && pair.includes("content.blocks"));
        assert!(!pair.includes("content.item_use") && !pair.includes("content.mobs"));
        assert!(!select(&["content.items"])?.includes("content.blocks"));
        let full = Selection::new(Mode::Full, Default::default()).plan()?;
        assert!(!full.includes("content.blocks") && !full.includes("content.block_item"));
        Ok(())
    }

    #[test]
    fn mobs_are_opt_in_and_spawn_eggs_link_both_registries() -> Result<()> {
        let mobs = select(&["content.mobs"])?;
        assert!(mobs.includes("content.mobs"));
        assert!(!mobs.includes("content.items") && !mobs.includes("content.spawn_egg"));
        assert!(!select(&["content.items"])?.includes("content.mobs"));
        let egg = select(&["content.spawn_egg"])?;
        assert!(egg.includes("content.mobs") && egg.includes("content.items"));
        assert!(!egg.includes("content.item_use") && !egg.includes("table.items"));
        let plain = Selection::new(Mode::Full, Default::default()).plan()?;
        assert!(!plain.includes("content.mobs") && !plain.includes("content.spawn_egg"));
        let linked = Selection::new(Mode::Full, ["content.spawn_egg".to_owned()].into()).plan()?;
        assert!(linked.includes("content.mobs") && linked.includes("content.items"));
        Ok(())
    }

    #[test]
    fn biome_ore_rules_do_not_require_mob_spawning_or_a_recipe() -> Result<()> {
        let key = "content.biome_ores";
        let plan = select(&[key])?;
        assert!(plan.includes(key) && plan.events.is_empty());
        for other in [
            "content.data",
            "content.mobs",
            "content.mob_spawn",
            "content.blocks",
            "table.blocks",
        ] {
            assert!(!plan.includes(other) && !select(&[other])?.includes(key));
        }
        for mode in [Mode::Selected, Mode::Full] {
            assert!(
                !Selection::new(mode, Default::default())
                    .plan()?
                    .includes(key)
            );
        }
        Ok(())
    }

    #[test]
    fn selector_constraints_do_not_register_biome_changes_by_themselves() -> Result<()> {
        let placement = "content.has_placement";
        let structure = "content.valid_structure";
        for (filter, other) in [(placement, structure), (structure, placement)] {
            assert!(!select(&[filter])?.includes("content.biome_features"));
            let plan = select(&["content.climate", filter])?;
            assert!(
                plan.includes(filter)
                    && !plan.includes(other)
                    && !plan.includes("content.placements")
            );
            assert!(!select(&["content.biome_ores"])?.includes(filter));
            assert!(
                !Selection::new(Mode::Full, Default::default())
                    .plan()?
                    .includes(filter)
            );
        }
        Ok(())
    }

    #[test]
    fn spawn_settings_only_share_the_biome_batch() -> Result<()> {
        let key = "content.biome_spawns";
        let plan = select(&[key])?;
        assert!(plan.includes("content.biome_features") && plan.includes(key));
        for other in [
            "content.climate",
            "content.vegetation",
            "content.biome_ores",
            "content.mobs",
        ] {
            assert!(!plan.includes(other) && !select(&[other])?.includes(key));
        }
        assert!(
            !Selection::new(Mode::Full, Default::default())
                .plan()?
                .includes(key)
        );
        Ok(())
    }

    #[test]
    fn only_builtin_packs_select_the_loader() -> Result<()> {
        let key = "content.builtin_packs";
        let plan = select(&[key])?;
        assert!(plan.includes("content.data") && plan.includes(key) && plan.events.is_empty());
        assert!(!plan.includes("content.datagen") && !plan.includes("content.server_data"));
        assert!(!select(&["content.datagen"])?.includes(key));
        assert!(
            !Selection::new(Mode::Full, Default::default())
                .plan()?
                .includes(key)
        );
        assert!(
            Selection::new(Mode::Full, [key.to_owned()].into())
                .plan()?
                .includes(key)
        );
        Ok(())
    }

    #[test]
    fn only_a_datagen_request_selects_the_provider() -> Result<()> {
        let key = "content.datagen";
        let plan = select(&[key])?;
        assert!(plan.includes("content.data") && plan.includes(key) && plan.events.is_empty());
        assert!(!plan.includes("content.items") && !plan.includes("content.biome_features"));
        assert!(!select(&["content.data"])?.includes(key));
        assert!(
            !Selection::new(Mode::Full, Default::default())
                .plan()?
                .includes(key)
        );
        assert!(
            Selection::new(Mode::Full, [key.to_owned()].into())
                .plan()?
                .includes(key)
        );
        Ok(())
    }

    #[test]
    fn climate_changes_only_share_the_biome_batch() -> Result<()> {
        let climate = select(&["content.climate"])?;
        assert!(climate.includes("content.biome_features") && climate.events.is_empty());
        for key in [
            "content.placements",
            "content.biome_ores",
            "content.vegetation",
            "content.data",
            "content.mob_spawn",
        ] {
            assert!(!climate.includes(key) && !select(&[key])?.includes("content.climate"));
        }
        assert!(
            !Selection::new(Mode::Full, Default::default())
                .plan()?
                .includes("content.climate")
        );
        Ok(())
    }

    #[test]
    fn placement_steps_only_share_the_feature_batch() -> Result<()> {
        for (one, other) in [
            ("content.biome_ores", "content.vegetation"),
            ("content.vegetation", "content.biome_ores"),
        ] {
            let plan = select(&[one])?;
            assert!(plan.includes(one) && plan.includes("content.biome_features"));
            assert!(!plan.includes(other) && !plan.includes("content.mob_spawn"));
        }
        assert!(!select(&["content.data"])?.includes("content.biome_features"));
        assert!(
            !Selection::new(Mode::Full, Default::default())
                .plan()?
                .includes("content.biome_features")
        );
        Ok(())
    }

    #[test]
    fn data_files_do_not_select_registry_adapters() -> Result<()> {
        let data = select(&["content.data"])?;
        assert!(data.includes("content.data") && data.events.is_empty());
        for key in [
            "content.items",
            "content.blocks",
            "content.mobs",
            "table.items",
            "table.blocks",
        ] {
            assert!(!data.includes(key) && !select(&[key])?.includes("content.data"));
        }
        let full = Selection::new(Mode::Full, Default::default()).plan()?;
        assert!(!full.includes("content.data"));
        Ok(())
    }

    #[test]
    fn server_message_ownership_uses_only_shared_lifecycle_adapters() -> Result<()> {
        let key = "event.ServerMessageDecoratorEvent.EVENT";
        let started = "event.ServerLifecycleEvents.SERVER_STARTED";
        let stopped = "event.ServerLifecycleEvents.SERVER_STOPPED";
        let plan = select(&[key])?;
        assert!(plan.decorates_chat());
        assert_eq!(plan.events.len(), 1);
        assert_eq!(plan.layout.objects, 3);
        assert_eq!(plan.decoration_hooks.len(), 2);
        assert_eq!(plan.adapter_events().count(), 3);
        for hook in &plan.decoration_hooks {
            let source = crate::decoration_lifecycle(hook, None, false).unwrap();
            assert!(!source.contains("fire("));
        }
        let adapter = crate::adapter(&plan.events[0], plan.layout);
        assert!(
            adapter.find("Decorators.active(a0)").unwrap() < adapter.find("Component[1]").unwrap()
        );
        assert!(adapter.contains("case 0 -> a1;"));
        let observed = select(&[key, started, stopped])?;
        assert!(observed.decoration_hooks.is_empty());
        assert_eq!(observed.adapter_events().count(), 3);
        for hook in observed
            .events
            .iter()
            .filter(|e| e.decoration_observer_flag().is_some())
        {
            let source = crate::decoration_lifecycle(hook, Some(observed.layout), false).unwrap();
            assert!(source.contains("observers") && source.matches("fire(").count() == 1);
        }
        let mixed = select(&[key, "filter.109.server.held_0"])?;
        assert_eq!(mixed.adapter_events().count(), 7);
        assert_eq!(mixed.decoration_hooks.len(), 1);
        let stop = mixed
            .held_cleanup
            .iter()
            .find(|e| e.name == "SERVER_STOPPED")
            .unwrap();
        let source = crate::held_lifecycle(stop, None, true).unwrap();
        assert!(source.contains("Decorators.stopped") && source.contains("forget("));
        assert!(crate::decoration_lifecycle(stop, None, true).is_none());
        let plain = select(&[started, stopped])?;
        assert!(!plain.decorates_chat() && plain.decoration_hooks.is_empty());
        let client = select(&["event.ClientReceiveMessageEvents.MODIFY_GAME"])?;
        assert!(!client.decorates_chat() && client.decoration_hooks.is_empty());
        assert!(!crate::adapter(&client.events[0], client.layout).contains("Decorators"));
        Ok(())
    }

    #[test]
    fn defining_items_is_independent_of_reading_the_registry() -> Result<()> {
        let key = "content.items";
        let plan = select(&[key])?;
        assert!(plan.includes(key));
        assert!(!plan.includes("table.items"));
        assert!(plan.events.is_empty() && plan.filters.is_empty());
        assert!(!select(&["table.items"])?.includes(key));
        assert!(
            !Selection::new(Mode::Full, Default::default())
                .plan()?
                .includes(key)
        );
        let linked = Selection::new(Mode::Full, [key.to_owned()].into()).plan()?;
        assert!(linked.includes(key));
        assert!(!linked.includes("content.item_use") && !linked.includes("content.creative"));
        let uses = select(&["content.item_use"])?;
        for name in ["Player", "Level", "InteractionHand", "InteractionResult"] {
            assert!(uses.includes(&format!("type.{name}")));
        }
        assert!(uses.includes(key) && uses.events.is_empty());
        assert!(!uses.includes("content.creative") && !uses.includes("table.items"));
        let tabs = select(&["content.creative"])?;
        assert!(tabs.includes(key) && !tabs.includes("content.item_use") && tabs.events.is_empty());
        Ok(())
    }

    #[test]
    fn client_play_is_explicit_and_revises_client_only_callbacks() -> Result<()> {
        for mode in [Mode::Full, Mode::Selected] {
            for requested in [None, Some("server.play")] {
                let calls = requested.into_iter().map(str::to_owned).collect();
                assert!(!Selection::new(mode, calls).plan()?.includes("client.play"));
            }
            let client = Selection::new(mode, ["client.play".into()].into()).plan()?;
            assert!(client.includes("server.play") && client.has_type("Minecraft"));
        }
        let channel = select(&["client.play"])?;
        assert!(channel.events.is_empty() && !channel.server_revisions());
        let tick = "event.ClientTickEvents.END_CLIENT_TICK";
        assert!(select(&["client.play", tick])?.server_revisions());
        assert!(!select(&["server.play", tick])?.server_revisions());
        Ok(())
    }

    #[test]
    fn play_channels_require_a_linked_registration_even_in_full_mode() -> Result<()> {
        let plain = select(&["server.commands", "event.ServerPlayConnectionEvents.JOIN"])?;
        assert!(!plain.includes("server.play"));
        let full = Selection::new(Mode::Full, Default::default()).plan()?;
        assert!(!full.includes("server.play"));
        let linked = Selection::new(Mode::Full, ["server.play".to_owned()].into()).plan()?;
        assert!(linked.includes("server.play"));
        let plan = select(&["server.play"])?;
        assert!(plan.includes("server.context"));
        assert!(!plan.includes("server.commands") && !plan.includes("server.permissions"));
        assert!(plan.events.is_empty() && plan.filters.is_empty());
        Ok(())
    }

    #[test]
    fn published_items_are_lazy_and_do_not_retain_an_item_table() -> Result<()> {
        assert!(select(&["server.held_gate"]).is_err());
        let plain = select(&["filter.109.server.main", "server.held_item"])?;
        assert!(!plain.includes("server.held_gate") && !plain.includes("server.held_filters"));
        let full = Selection::new(Mode::Full, Default::default()).plan()?;
        assert!(!full.includes("server.held_gate") && !full.includes("server.held_filters"));
        let reader = select(&["filter.109.server.main.held_65535"])?;
        assert!(reader.includes("server.held_gate") && !reader.includes("server.context"));
        assert_eq!(reader.events.len(), 1);
        assert_eq!(reader.held_cleanup.len(), 4);
        assert_eq!(reader.adapter_events().count(), 5);
        assert!(plain.held_cleanup.is_empty());
        let observed = select(&[
            "filter.109.server.held_0",
            "event.ServerPlayConnectionEvents.DISCONNECT",
        ])?;
        assert_eq!(observed.held_cleanup.len(), 3);
        let disconnect = observed
            .events
            .iter()
            .find(|event| event.name == "DISCONNECT")
            .unwrap();
        let cleanup = crate::held_lifecycle(disconnect, None, false).unwrap();
        assert!(cleanup.contains("retire(a1, a0)") && !cleanup.contains("fire("));
        let notify = crate::held_lifecycle(disconnect, Some(observed.layout), false).unwrap();
        assert!(notify.find("retire(a1, a0)").unwrap() < notify.find("fire(").unwrap());
        assert!(notify.contains("a1.isSameThread()") && notify.contains("Integer.MIN_VALUE"));
        let forced = Selection::new(
            Mode::Full,
            [
                "filter.109.server.held_0".to_owned(),
                "server.held_filters".to_owned(),
            ]
            .into(),
        )
        .plan()?;
        assert!(forced.held_interactions() && forced.includes("server.held_filters"));
        assert!(forced.held_cleanup.is_empty());
        assert_eq!(forced.adapter_events().count(), forced.events.len());
        assert_eq!(observed.adapter_events().count(), 5);
        assert_eq!(
            observed
                .adapter_events()
                .filter(|e| e.name == "DISCONNECT")
                .count(),
            1
        );
        assert_eq!(
            reader.filters[&109][0].interaction.unwrap().held,
            Some(u16::MAX)
        );
        let publisher = select(&["server.held_filters"])?;
        assert!(!publisher.includes("server.held_gate") && publisher.includes("server.context"));
        assert!(!publisher.includes("table.items") && !publisher.includes("server.commands"));
        let actual = select(&["filter.109.server.held_0", "server.held_filters"])?;
        assert!(actual.includes("server.held_gate") && actual.includes("server.context"));
        assert!(!actual.includes("table.items") && !actual.includes("field.item"));
        Ok(())
    }

    #[test]
    fn scoped_ticks_require_only_their_own_lifecycle_endpoints() -> Result<()> {
        let ordinary = select(&["filter.38.player.pending_1"])?;
        assert!(!ordinary.scoped_ticks());
        assert!(ordinary.session_join.is_none());
        assert_eq!(ordinary.events.len(), 1);
        for selector in ["session_snapshot_1", "session_pending_8"] {
            let plan = select(&[&format!("filter.38.player.{selector}")])?;
            assert!(plan.scoped_ticks());
            assert!(plan.includes("session.join"));
            assert_eq!(
                plan.session_join.as_ref().unwrap().key(),
                "event.ClientPlayConnectionEvents.JOIN"
            );
            assert!(!plan.includes("type.PacketSender"));
            if selector == "session_pending_8" {
                assert_eq!(plan.layout.objects, 2);
            }
            let observed = select(&[
                &format!("filter.38.player.{selector}"),
                "event.ClientPlayConnectionEvents.JOIN",
            ])?;
            assert!(observed.session_join.is_none());
            assert!(observed.includes("type.PacketSender"));
            assert_eq!(observed.layout.objects, 3);
            assert!(plan.includes("event.ClientPlayConnectionEvents.DISCONNECT"));
            assert!(plan.includes("event.ClientLifecycleEvents.CLIENT_STOPPING"));
            assert_eq!(plan.events.len(), 3);
        }
        for invalid in [
            "filter.38.session_pending_1",
            "filter.38.player.session_player",
            "filter.63.player.session_snapshot_8",
        ] {
            assert!(select(&[invalid]).is_err());
        }
        Ok(())
    }

    #[test]
    fn busy_words_are_shared_by_event_and_selected_only_as_needed() -> Result<()> {
        let available = select(&["filter.38.player.snapshot_1"])?;
        assert_eq!(available.publication_words(), 512);
        assert_eq!(available.admission().next(), None);
        let one = select(&["filter.38.player.pending_1", "filter.38.player.pending_8"])?;
        assert_eq!(one.publication_words(), 544);
        assert_eq!(one.admission().collect::<Vec<_>>(), vec![(38, 512)]);
        let both = select(&[
            "filter.38.player.pending_1",
            "filter.37.player.pending_8",
            "filter.63.every_5",
        ])?;
        assert_eq!(both.publication_words(), 576);
        assert_eq!(
            both.admission().collect::<Vec<_>>(),
            vec![(37, 512), (38, 544)]
        );
        for invalid in [
            "filter.38.pending_1",
            "filter.38.player.pending_0",
            "filter.38.player.pending_4.pending_2",
            "filter.63.player.pending_1",
        ] {
            assert!(select(&[invalid]).is_err());
        }
        Ok(())
    }

    #[test]
    fn player_snapshots_only_retain_requested_data() -> Result<()> {
        let inventory = "filter.38.player.snapshot_1";
        let observed = select(&[inventory, "field.count"])?;
        assert_eq!(
            observed.layout,
            Layout {
                objects: 3,
                scalars: 1
            }
        );
        assert!(observed.includes("snapshot.Inventory"));
        assert!(observed.includes("field.is_empty"));
        assert!(observed.includes("field.count"));
        assert!(!observed.includes("field.name"));
        assert!(!observed.includes("table.items"));
        assert!(!observed.has_type("LocalPlayer"));
        let named = select(&[inventory, "field.item"])?;
        assert!(named.includes("table.items"));
        let vector = select(&["filter.38.player.world.snapshot_2"])?;
        assert_eq!(
            vector.layout,
            Layout {
                objects: 2,
                scalars: 4
            }
        );
        assert!(!vector.has_type("ClientLevel"));
        assert!(!vector.includes("snapshot.Inventory"));
        let mixed = select(&[
            inventory,
            "filter.38.player.snapshot_14",
            "filter.38.player.world",
        ])?;
        assert_eq!(
            mixed.layout,
            Layout {
                objects: 6,
                scalars: 4
            }
        );
        assert!(mixed.has_type("LocalPlayer"));
        assert!(mixed.has_type("ClientLevel"));
        for invalid in [
            "filter.38.snapshot_2",
            "filter.38.player.snapshot_1.enter",
            "filter.38.player.snapshot_1.snapshot_2",
            "filter.38.player.snapshot_16",
            "filter.63.player.snapshot_1",
            "filter.105.snapshot_1",
        ] {
            assert!(select(&[invalid]).is_err(), "{invalid}");
        }
        Ok(())
    }

    #[test]
    fn usage_markers_merge_duplicates_and_reject_malformed_inputs() -> Result<()> {
        let key = "event.ClientTickEvents.END_CLIENT_TICK";
        let raw = format!(
            "{}_ignored_{}{}",
            marker(key),
            marker("table.items"),
            marker(key)
        );
        assert_eq!(
            markers(raw.as_bytes())?,
            BTreeSet::from([key.to_string(), "table.items".to_owned()])
        );
        assert!(markers(PREFIX.as_bytes()).is_err());
        assert!(markers(marker("").as_bytes()).is_err());
        assert!(select(&["method.Unbound.call"]).is_err());
        let previous = Selection {
            api: "previous".into(),
            mode: Mode::Selected,
            calls: BTreeSet::new(),
        };
        assert!(previous.plan().is_err());
        Ok(())
    }

    #[test]
    fn tick_capture_layout_matches_the_generated_mask_coordinates() -> Result<()> {
        let choices = [
            "filter.38.player.enter",
            "filter.38.world.every_2",
            "filter.63.once",
        ];
        assert!(select(&choices).is_err()); // once is normalized to take_1 by the builder.
        let plan = select(&[choices[0], choices[1], "filter.63.take_1"])?;
        assert_eq!(
            plan.layout,
            Layout {
                objects: 4,
                scalars: 1
            }
        );
        assert!(plan.has_type("LocalPlayer") && plan.has_type("ClientLevel"));
        assert!(!plan.includes("method.Minecraft.player"));
        let output = emit::bindings(&projection(), &catalog(), &plan, false)?;
        let tokens: String = output.split_whitespace().collect();
        assert!(tokens.contains("38i32=>Some((3usize,0usize))"));
        assert!(tokens.contains("63i32=>Some((1usize,0usize))"));
        assert!(tokens.contains("Stored::LocalPlayer"));
        assert!(tokens.contains("Stored::ClientLevel"));

        let simple = select(&["event.ClientTickEvents.END_CLIENT_TICK"])?;
        assert_eq!(
            simple.layout,
            Layout {
                objects: 1,
                scalars: 0
            }
        );
        assert!(simple.filters.is_empty());
        let too_long = marker(&"a".repeat(240));
        assert!(
            markers(too_long.as_bytes())
                .unwrap_err()
                .to_string()
                .contains("239")
        );
        Ok(())
    }

    #[test]
    fn snapshots_keep_only_observed_columns_and_their_lookups() -> Result<()> {
        let plan = select(&["snapshot.Inventory", "field.name", "field.count"])?;
        assert!(plan.has_type("Inventory"));
        assert!(!plan.has_type("ItemStack"));
        assert!(!plan.includes("snapshot.ItemStack"));
        assert!(plan.includes("field.is_empty"));
        assert!(!plan.includes("field.damage"));
        assert!(!plan.includes("table.items"));
        assert!(!plan.snapshot_ids());
        let keys = select(&["table.items", "snapshot.ItemStack", "field.count"])?;
        assert!(keys.includes("table.items"));
        assert!(!keys.snapshot_ids());
        let plan = select(&["snapshot.ItemStack", "field.item"])?;
        assert!(plan.snapshot_ids());
        assert_eq!(
            plan.retained["table.items"],
            BTreeSet::from(["field.item".to_owned()])
        );
        assert!(!plan.includes("table.blocks"));
        assert!(!select(&["field.item"])?.includes("table.items"));
        Ok(())
    }

    #[test]
    fn methods_retain_receiver_parameters_and_typed_returns() -> Result<()> {
        let plan = select(&[
            "method.Level.block_state",
            "method.PlayerList.players",
            "method.Player.item_in_hand",
        ])?;
        for ty in [
            "Level",
            "BlockState",
            "BlockPos",
            "PlayerList",
            "ServerPlayer",
            "Player",
            "InteractionHand",
            "ItemStack",
        ] {
            assert!(plan.has_type(ty), "missing {ty}");
        }
        assert!(plan.includes("to_java.InteractionHand"));
        assert!(!plan.includes("from_java.InteractionHand"));
        assert!(!plan.includes("table.items"));
        Ok(())
    }

    #[test]
    fn nearby_blocks_does_not_require_rendering_or_a_registry_copy() -> Result<()> {
        let plan = select(&["client.nearby_blocks"])?;
        assert_eq!(plan.retained.len(), 1);
        assert!(plan.events.is_empty());
        assert!(!select(&[])?.includes("client.nearby_blocks"));
        Ok(())
    }

    #[test]
    fn key_registration_needs_only_the_client_view() -> Result<()> {
        for mode in [Mode::Selected, Mode::Full] {
            let mut selection = Selection::new(mode, BTreeSet::new());
            assert!(!selection.plan()?.includes("client.keys"));
            selection.calls.insert("client.keys".to_owned());
            let plan = selection.plan()?;
            assert!(plan.includes("client.keys") && plan.has_type("Minecraft"));
            assert!(!plan.includes("client.options") && !plan.includes("client.startup"));
            assert!(!plan.includes("client.keys.consume_click.v1"));
            selection.calls.clear();
            selection
                .calls
                .insert("client.keys.consume_click.v1".into());
            let clicks = selection.plan()?;
            assert!(
                clicks.includes("client.keys") && clicks.includes("client.keys.consume_click.v1")
            );
        }
        let keys = select(&["client.keys"])?;
        assert!(keys.events.is_empty());
        assert!(!keys.includes("table.items") && !keys.includes("content.items"));
        assert!(!keys.includes("client.sections") && !keys.includes("section.read"));
        Ok(())
    }

    #[test]
    fn fluid_models_are_independent_of_transfers_and_containers() -> Result<()> {
        let key = "content.custom_fluids";
        for mode in [Mode::Selected, Mode::Full] {
            let mut selection = Selection::new(mode, BTreeSet::new());
            assert!(!selection.plan()?.includes(key));
            selection.calls.insert(key.into());
            let plan = selection.plan()?;
            assert!(plan.includes(key));
            assert!(!plan.includes("content.transfer_api"));
            assert!(!plan.includes("content.item_fluids"));
        }
        Ok(())
    }

    #[test]
    fn full_build_links_container_support_only_for_real_providers() -> Result<()> {
        let keys = [
            "event.FluidStorage.GENERAL_COMBINED_PROVIDER",
            "event.FluidStorage.COMBINED_ITEM_API_PROVIDER",
        ];
        for key in keys {
            let mut selection = Selection::new(Mode::Full, BTreeSet::from(["all".to_owned()]));
            let plain = selection.plan()?;
            assert!(!plain.includes(key));
            assert!(!plain.includes("content.item_fluids"));
            selection.calls.insert(key.to_owned());
            let active = selection.plan()?;
            assert!(active.includes(key));
            assert!(active.includes("content.item_fluids"));
            assert!(active.includes("content.transfer_api"));
            assert!(!active.includes("content.fluid_tank"));
            assert!(
                keys.iter()
                    .filter(|other| **other != key)
                    .all(|other| !active.includes(other))
            );
        }
        Ok(())
    }

    #[test]
    fn full_bindings_do_not_activate_unrequested_services() -> Result<()> {
        for marker in ["all", "full-api"] {
            let mut selection = Selection::new(Mode::Full, BTreeSet::from([marker.into()]));
            let plain = selection.plan()?;
            assert!(plain.full() && plain.includes("snapshot.Inventory"));
            assert!(!plain.retained.keys().any(|key| linked_registration(key)));
            assert!(!plain.includes("section.stream") && !plain.includes("vulkan.dispatch"));
            selection
                .calls
                .extend(["client.sections", "vulkan.world", "client.options"].map(String::from));
            let renderer = selection.plan()?;
            for key in [
                "section.stream",
                "client.sections",
                "vulkan.world",
                "vulkan.dispatch",
                "client.options",
            ] {
                assert!(renderer.includes(key), "{key}");
            }
            for key in [
                "vulkan.ray_query",
                "vulkan.prepare",
                "vulkan.frame",
                "client.startup",
            ] {
                assert!(!renderer.includes(key), "{key}");
            }
        }
        Ok(())
    }

    #[test]
    fn client_stream_shares_the_reader_without_adding_volume_copies() -> Result<()> {
        let stream = select(&["client.sections"])?;
        assert!(stream.includes("section.read"));
        assert!(stream.includes("section.stream"));
        assert!(!stream.includes("client.light") && !stream.includes("section.light"));
        assert!(!stream.includes("section.clip"));
        assert!(!stream.includes("server.commands"));
        assert!(stream.events.is_empty());
        for feature in ["client.options", "client.startup", "client.nearby_blocks"] {
            let ui = select(&[feature])?;
            assert!(!ui.includes("section.read"));
            assert!(!ui.includes("client.sections"));
        }
        Ok(())
    }

    #[test]
    fn leaf_coverage_is_opt_in_even_in_full_mode() -> Result<()> {
        for mode in [Mode::Selected, Mode::Full] {
            for root in ["client.sections", "client.light", "client.neighborhood"] {
                let mut selection = Selection::new(mode, BTreeSet::new());
                selection.calls.insert(root.into());
                assert!(!selection.plan()?.includes("client.leaf_coverage"));
            }
            let mut selection = Selection::new(mode, BTreeSet::new());
            selection.calls.insert("client.leaf_coverage".into());
            let plan = selection.plan()?;
            for key in [
                "client.leaf_coverage",
                "client.sections",
                "section.stream",
                "section.read",
            ] {
                assert!(plan.includes(key), "{key}");
            }
            for key in ["client.light", "client.neighborhood"] {
                assert!(!plan.includes(key), "{key}");
            }
            // Full mode includes shared readers even without a client capture.
            for key in ["section.light", "section.clip"] {
                assert_eq!(plan.includes(key), mode == Mode::Full, "{key}");
            }
        }
        Ok(())
    }

    #[test]
    fn selected_neighborhood_is_independent_of_streams() -> Result<()> {
        for mode in [Mode::Selected, Mode::Full] {
            let mut selection = Selection::new(mode, BTreeSet::new());
            assert!(!selection.plan()?.includes("client.neighborhood"));
            selection.calls.insert("client.neighborhood".into());
            let plan = selection.plan()?;
            for key in [
                "client.neighborhood",
                "section.read",
                "section.clip",
                "section.light",
            ] {
                assert!(plan.includes(key), "{key}");
            }
            for key in ["client.sections", "client.light", "section.stream"] {
                assert!(!plan.includes(key), "{key}");
            }
        }
        let selected = select(&["client.neighborhood"])?;
        assert!(selected.events.is_empty());
        assert!(!selected.includes("client.nearby_blocks"));
        assert!(!selected.includes("server.context"));
        Ok(())
    }

    #[test]
    fn light_capture_reuses_the_section_stream_and_requires_opt_in() -> Result<()> {
        for mode in [Mode::Selected, Mode::Full] {
            let mut selection = Selection::new(mode, BTreeSet::new());
            assert!(!selection.plan()?.includes("client.light"));
            selection.calls.insert("client.light".into());
            let plan = selection.plan()?;
            for key in [
                "client.sections",
                "client.light",
                "section.stream",
                "section.light",
                "section.read",
            ] {
                assert!(plan.includes(key), "{key}");
            }
            assert!(!plan.includes("vulkan.dispatch"));
        }
        Ok(())
    }

    #[test]
    fn command_observation_requires_execution_and_source_only() -> Result<()> {
        let observed = select(&["server.command_java"])?;
        for key in [
            "server.commands",
            "server.source_java",
            "server.context",
            "server.permissions",
        ] {
            assert!(observed.includes(key));
        }
        assert!(!observed.includes("server.level"));
        assert!(!observed.includes("server.level_java"));
        assert!(
            !select(&["server.commands", "server.source_java"])?.includes("server.command_java")
        );
        Ok(())
    }

    #[test]
    fn actor_and_message_methods_are_selected_independently() -> Result<()> {
        let methods = [
            "server.chat",
            "server.player_name",
            "server.levels",
            "server.with_level",
            "server.level_java",
            "server.source_java",
            "server.player_context",
            "server.permissions",
            "server.online_player",
            "server.held_item",
            "server.held_name",
            "server.flight",
            "server.game_time",
            "server.item_name",
            "server.give_item",
            "server.config_dir",
        ];
        for method in methods {
            let plan = select(&[method])?;
            assert!(plan.includes("server.context"));
            assert!(!plan.includes("server.commands"));
            assert!(!plan.includes("server.blocks"));
            assert!(!plan.includes("table.items"));
            for other in methods {
                assert_eq!(plan.includes(other), method == other);
            }
        }
        Ok(())
    }

    #[test]
    fn biome_transfers_do_not_pull_in_blocks_or_commands() -> Result<()> {
        let operations = [
            "server.biomes",
            "server.snapshot_biomes",
            "server.apply_biomes",
        ];
        for key in operations {
            let plan = select(&[key])?;
            assert!(plan.includes("server.context"));
            assert!(plan.includes("server.level"));
            assert_eq!(plan.includes("server.transfers"), key != "server.biomes");
            for operation in operations {
                assert_eq!(plan.includes(operation), key == operation);
            }
            for other in [
                "server.blocks",
                "server.commands",
                "table.blocks",
                "section.read",
                "server.transfer_bytes",
                "server.apply_into",
                "server.snapshot_into",
            ] {
                assert!(!plan.includes(other));
            }
        }
        Ok(())
    }

    #[test]
    fn commands_omit_block_helpers_until_requested() -> Result<()> {
        let with_tags = select(&["server.snapshot_points_with_entities"])?;
        assert!(with_tags.includes("server.transfers"));
        assert!(with_tags.includes("server.context"));
        for key in [
            "server.commands",
            "server.blocks",
            "server.block_entities",
            "server.block_updates",
            "server.snapshot_points_into",
            "server.snapshot",
            "server.snapshot_into",
            "server.apply",
            "server.apply_into",
        ] {
            assert!(!with_tags.includes(key));
            assert!(!select(&[key])?.includes("server.snapshot_points_with_entities"));
        }
        let destroy = select(&["server.destroy_blocks"])?;
        assert!(destroy.includes("server.transfers"));
        assert!(destroy.includes("server.context"));
        for key in [
            "server.commands",
            "server.blocks",
            "server.block_entities",
            "server.block_updates",
            "server.snapshot_points_into",
            "server.snapshot_points_with_entities",
            "server.snapshot",
            "server.snapshot_into",
            "server.apply",
            "server.apply_into",
        ] {
            assert!(!destroy.includes(key));
            assert!(!select(&[key])?.includes("server.destroy_blocks"));
        }
        let sparse = select(&["server.snapshot_points_into"])?;
        assert!(sparse.includes("server.transfers"));
        assert!(sparse.includes("server.context"));
        assert!(!sparse.includes("server.commands"));
        for key in [
            "server.snapshot",
            "server.snapshot_into",
            "server.apply",
            "server.apply_into",
            "server.transfer_bytes",
        ] {
            assert!(!sparse.includes(key));
        }
        let plain = select(&["server.commands"])?;
        assert!(plain.includes("server.context"));
        assert!(plain.includes("server.permissions"));
        assert!(!plain.includes("server.blocks"));
        let blocks = select(&["server.blocks"])?;
        assert!(blocks.includes("server.context"));
        assert!(blocks.events.is_empty());
        assert!(!blocks.includes("table.blocks"));
        assert!(!blocks.includes("server.block_entities"));
        assert!(!blocks.includes("server.block_properties"));
        assert!(!blocks.includes("server.block_updates"));
        let updates = select(&["server.block_updates"])?;
        assert!(updates.includes("server.context"));
        assert!(updates.includes("server.level"));
        assert!(!updates.includes("server.blocks"));
        assert!(!updates.includes("server.transfers"));
        assert!(!updates.includes("server.commands"));
        let properties = select(&["server.block_properties"])?;
        assert!(properties.includes("server.blocks"));
        assert!(!properties.includes("server.transfers"));
        assert!(!properties.includes("table.blocks"));
        let entities = select(&["server.block_entities"])?;
        assert!(entities.includes("server.blocks"));
        assert!(entities.includes("server.context"));
        for op in ["snapshot", "apply"] {
            let array = format!("server.{op}");
            let direct = format!("{array}_into");
            let copy = select(&[&array])?;
            let into = select(&[&direct])?;
            assert!(copy.includes("server.blocks"));
            assert!(into.includes("server.context"));
            assert!(into.includes("server.transfers"));
            assert!(!copy.includes("server.transfers"));
            assert!(!into.includes(&array));
            assert!(!blocks.includes(&array));
            for selection in [copy, into] {
                assert_eq!(selection.includes("section.read"), op == "snapshot");
                assert_eq!(selection.includes("section.clip"), op == "snapshot");
                assert!(!selection.includes("section.stream"));
            }
        }
        assert!(!select(&[])?.includes("server.commands"));
        Ok(())
    }

    #[test]
    fn empty_mod_has_no_java_types_or_dispatch_body() -> Result<()> {
        let plan = select(&[])?;
        let rust = emit::bindings(&projection(), &catalog(), &plan, false)?;
        assert!(!rust.contains("net.minecraft"));
        assert!(!rust.contains("bind_java_type"));
        assert!(!rust.contains("extern"));
        assert!(plan.retained.is_empty());
        Ok(())
    }

    #[test]
    fn item_cursor_and_enchantment_methods_do_not_expand_neighboring_bindings() -> Result<()> {
        let cursor = select(&["method.SlotAccess.set"])?;
        assert!(cursor.has_type("SlotAccess") && cursor.has_type("ItemStack"));
        assert!(!cursor.has_type("Slot") && !cursor.includes("method.SlotAccess.stack"));
        let pickup = select(&["method.Slot.may_pickup"])?;
        assert!(pickup.has_type("Slot") && pickup.has_type("Player"));
        assert!(!pickup.has_type("SlotAccess") && !pickup.includes("method.Slot.set"));
        // Loot and enchantment holders have the same erased class and method.
        for (kind, other) in [
            ("EnchantmentHolder", "LootTableHolder"),
            ("LootTableHolder", "EnchantmentHolder"),
        ] {
            let holder = select(&[&format!("method.{kind}.registered_name")])?;
            assert!(holder.has_type(kind) && !holder.has_type(other));
        }
        let build = select(&["method.EnchantmentBuilder.build"])?;
        assert!(build.has_type("EnchantmentBuilder") && build.has_type("Identifier"));
        assert!(build.has_type("Enchantment") && !build.has_type("EnchantmentHolder"));
        assert!(!build.has_type("ItemStack") && !build.includes("method.Enchantment.weight"));
        let support = select(&["method.Enchantment.is_supported_item"])?;
        assert!(support.has_type("ItemStack") && !support.has_type("EnchantmentBuilder"));
        Ok(())
    }

    #[test]
    fn data_factories_preserve_typed_dependencies_and_receiver_isolation() -> Result<()> {
        let adv = select(&["method.Advancement.to_builder"])?;
        assert!(adv.has_type("Advancement") && adv.has_type("AdvancementBuilder"));
        assert!(!adv.has_type("LootTable") && !adv.includes("method.AdvancementBuilder.build"));
        let holder = select(&["method.AdvancementHolder.value"])?;
        assert!(holder.has_type("Advancement") && !holder.has_type("AdvancementBuilder"));
        let loot = select(&[
            "method.LootTable.to_builder",
            "method.LootTableBuilder.build",
        ])?;
        assert!(loot.has_type("LootTable") && loot.has_type("LootTableBuilder"));
        assert!(!loot.has_type("Advancement") && !loot.has_type("ItemStack"));
        Ok(())
    }

    #[test]
    fn tab_output_selects_the_exact_read_and_write_columns() -> Result<()> {
        let output = "event.CreativeModeTabEvents.MODIFY_OUTPUT_ALL";
        let read = select(&[output, "method.CreativeTabOutput.display_stacks"])?;
        assert!(read.has_type("ItemStack") && read.has_type("CreativeTabOutput"));
        assert!(!read.has_type("CreativeTabVisibility") && !read.includes("table.items"));
        let write = select(&[output, "method.CreativeTabOutput.accept"])?;
        assert!(
            write.has_type("CreativeTabVisibility")
                && write.includes("to_java.CreativeTabVisibility")
        );
        assert!(!write.includes("method.CreativeTabOutput.display_stacks"));
        assert!(!write.includes("table.items"));
        Ok(())
    }

    #[test]
    fn command_callbacks_keep_each_dispatcher_on_its_own_side() -> Result<()> {
        let registration = "event.CommandRegistrationCallback.EVENT";
        let client = "event.ClientCommandRegistrationCallback.EVENT";
        let server = select(&[registration])?;
        assert_eq!((server.layout.objects, server.layout.scalars), (2, 1));
        assert!(server.has_type("ServerCommandDispatcher"));
        assert!(server.has_type("CommandBuildContext") && server.has_type("CommandSelection"));
        assert!(!server.has_type("ClientCommandDispatcher") && !server.includes("server.commands"));
        assert_eq!(server.events[0].behavior, crate::Behavior::Ordered);
        assert!(!server.events[0].client);
        let local = select(&[client, "server.commands"])?;
        assert!(local.events[0].client);
        assert!(local.has_type("ClientCommandDispatcher"));
        assert!(!local.has_type("ServerCommandDispatcher") && !local.has_type("CommandSelection"));
        assert_eq!((local.layout.objects, local.layout.scalars), (2, 0));
        assert!(local.command_registration().is_none());
        let both = select(&[registration, "server.commands", client])?;
        assert_eq!((both.layout.objects, both.layout.scalars), (3, 1));
        assert_eq!(
            both.command_registration().unwrap().family(),
            "CommandRegistrationCallback"
        );
        assert!(both.server_revisions());
        Ok(())
    }

    #[test]
    fn event_layout_and_enum_transfer_follow_selected_signatures() -> Result<()> {
        let tick = select(&["event.ClientTickEvents.END_CLIENT_TICK"])?;
        assert_eq!(
            tick.layout,
            Layout {
                objects: 1,
                scalars: 0
            }
        );
        let use_item = select(&["event.BlockEvents.USE_ITEM_ON"])?;
        assert_eq!(
            use_item.layout,
            Layout {
                objects: 6,
                scalars: 1
            }
        );
        assert!(use_item.includes("type.InteractionResult"));
        assert!(use_item.has_type("InteractionHand"));
        assert!(!use_item.includes("to_java.InteractionHand"));
        assert!(!use_item.includes("from_java.InteractionHand"));
        let adapter = crate::adapter(&use_item.events[0], use_item.layout);
        assert!(adapter.contains("a5.ordinal()"));
        assert!(adapter.contains("Interactions.result("));
        Ok(())
    }

    #[test]
    fn fingerprint_only_reuses_the_embedded_catalog() {
        let embedded = fingerprint();
        assert_eq!(embedded, schema_fingerprint(CATALOG, STATICS));
        assert_ne!(embedded, schema_fingerprint("{}", STATICS));
        assert_ne!(embedded, schema_fingerprint(CATALOG, ""));
        assert_eq!(embedded, fingerprint());
    }

    #[test]
    fn every_validated_event_can_be_projected_independently() -> Result<()> {
        let api = projection();
        let report = catalog();
        for e in &report.events {
            let choice = Selection::new(Mode::Selected, BTreeSet::from([e.key()]));
            let plan = plan(&api, &report, choice)?;
            assert_eq!(plan.events.len(), 1);
            let source = emit::bindings(&api, &report, &plan, false)?;
            assert!(!source.contains(PREFIX));
            assert!(!source.contains("omitted("));
            assert_eq!(
                crate::adapter(e, plan.layout).matches(".register(").count(),
                1
            );
        }
        Ok(())
    }
}
