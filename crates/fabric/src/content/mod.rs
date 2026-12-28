//! Register blocks, items and [mobs](mob) from the common mod initializer.
//!
//! ```no_run
//! use fabric::content::{Item, Rarity, item};
//! use fabric::prelude::*;
//!
//! #[fabric::init(id = "amber")]
//! pub struct Amber;
//!
//! impl ModInitializer for Amber {
//!     fn on_initialize() {
//!         let key = item!("amber:gem", texture = "minecraft:item/amethyst_shard",
//!             en_us = "Amber", fr_fr = "Ambre").expect("valid item identifier");
//!         key.register(|| Item::new().stacks_to(16).rarity(Rarity::Rare))
//!             .expect("register amber");
//!     }
//! }
//! ```
//!
//! The JVM creates the items in registration order after a successful
//! `on_initialize`, before installing the mod's listeners. Use [ItemKey::parse] with hand-authored
//! resources or [item!] to generate the assets for a literal key. The returned keys are
//! stable names. Resolve an [item ID](crate::minecraft::ItemId) from the
//! server's registry later, after every mod has registered.
//!
//! `item!` accepts one optional model choice. `model = "minecraft:item/stick"`
//! references a model directly. `texture = "amber:item/gem"` and
//! `handheld = "amber:item/axe"` generate a flat or handheld model and its
//! item definition. Supply your own textures under `resources/assets/` or
//! reference existing ones by identifier. `mob!("amber:pet", en_us = "Pet")`
//! creates a [mob::MobKey] with a localized name.
//!
//! `block!` accepts `texture = "amber:block/brick"` for a uniform cube
//! or `model = "minecraft:block/stone"` for an existing block model. Both
//! generate a single-variant blockstate. Add `item = true` for a matching
//! item definition and register the item with [BlockKey::register_item].
//! For custom states and multipart variants, supply your own blockstate
//! and use the macro only for translations.
//!
//! `block!("amber:ore", drop = "amber:gem", drop_count = 2, silk_touch = true)`
//! emits a vanilla block loot table. Without Silk Touch it drops two gems,
//! subject to vanilla explosion decay. With Silk Touch it drops one ore item.
//! A plain `drop = "self"` drops the block item. Both forms that return the
//! block itself need [BlockKey::register_item]. Omit `drop` to supply a custom
//! table in `resources/data/amber/loot_table/blocks/ore.json`.
//!
//! Use `mineable = Pickaxe(Iron)` on [block!] to add the block to the vanilla
//! pickaxe and iron-tier tags. Register the resulting [MineableBlockKey] to
//! require a correct tool for drops. Choose `Pickaxe`, `Axe`, `Hoe` or
//! `Shovel`, optionally followed by `(Stone)`, `(Iron)` or `(Diamond)`.
//! Generated tags add only your block IDs. If you provide these tag files
//! yourself, use [Block::requires_correct_tool] directly instead.
//!
//! Use the macros at registration sites. Cargo Fabric packages declarations
//! retained in linked code, even behind runtime conditions. A declaration
//! alone does not select registration support. Translation keys merge with
//! authored language files. Conflicting keys and model files are errors.
//!
//! Call [recipe!], [item_tag!] and [block_tag!] in linked code to package
//! vanilla data files. No item registration or event subscription is needed.
//! Use the mod namespace for each recipe or tag ID. Ingredients may
//! reference other namespaces or use `#namespace:tag`. Tags add to existing
//! game data. A file at the same path in `resources/data/` is a conflict.
//!
//! ```no_run
//! use fabric::content::{item_tag, recipe};
//!
//! item_tag!("amber:gems", values = ["amber:gem", "minecraft:emerald"]);
//! recipe!("amber:torch", result = "minecraft:torch", count = 4,
//!     pattern = ["G", "S"], key = {'G' => "#amber:gems", 'S' => "minecraft:stick"},
//!     unlock = "#amber:gems");
//! recipe!("amber:press", result = "amber:gem",
//!     ingredients = ["minecraft:quartz", "minecraft:honeycomb"]);
//! recipe!("amber:smelt", result = "amber:gem",
//!     smelting = "amber:raw", experience = 0.5, cooking_time = 200);
//! recipe!("amber:cut", result = "amber:gem", stonecutting = "amber:block");
//! ```
//!
//! `pattern` uses up to three equal-width rows of up to three ASCII
//! characters. Spaces represent empty slots. The optional `unlock` ingredient
//! adds a recipe book advancement. Minecraft resolves ingredients on reload,
//! so the referenced items and tags must be available in the installed packs.
//!
//! ## Compound recipe ingredients
//!
//! In any recipe input, replace a single ID with `AnyOf(...)` (union),
//! `AllOf(...)` (intersection), `Except(base, excluded)` or
//! `Components(base, damage = 0)` (exact component values). Combine 2 to
//! 16 alternatives, nesting up to eight levels and 64 total terms per input.
//! Components support `damage`, `max_damage`, `max_stack_size` and `glint`
//! (the explicit enchantment glint override). Omitted components do not
//! constrain the match. A missing component differs from a set value.
//!
//! ```no_run
//! use fabric::content::recipe;
//!
//! recipe!("amber:repair", result = "amber:tool",
//!     ingredients = [
//!         Components("amber:tool", damage = 1),
//!         Except(AnyOf("#amber:gems", "minecraft:quartz"), "minecraft:emerald"),
//!     ]);
//! ```
//!
//! Minecraft resolves the tags and Fabric API handles testing and sync.
//! Results and recipe book unlock triggers remain simple resource IDs
//! (or a tag for an unlock).
//!
//! # Weighted loot tables
//!
//! ```
//! use fabric::content::loot_table;
//! loot_table!(
//!     "amber:chests/ruins",
//!     context = Chest,
//!     rolls = 1..=3,
//!     entries = [
//!         Item("minecraft:iron_ingot", weight = 3, count = 1..=4),
//!         Item("minecraft:diamond"),
//!         Empty(weight = 2),
//!     ],
//!     when = AllMods("amber"),
//! );
//! ```
//!
//! [loot_table!] generates one vanilla loot pool. Reference the table by its
//! qualified ID. It does not inject drops into existing tables. Use `Chest`
//! for loot generated with an origin or `Empty` for parameterless rolls.
//! Minecraft performs the weighted draws with replacement and splits stacks
//! at their item limits. Entries accept integer weights from 1 to 65535.
//! Rolls (1–64) and item counts (1–99) accept literals or inclusive ranges.
//! Defaults are one roll, one item and weight one. Use one to 64 entries.
//! `when` supports the same conditions as recipes and advancements.
//!
//! # Built-in packs
//!
//! ```
//! use fabric::content::builtin_pack;
//! builtin_pack!("amber:extra", DefaultEnabled);
//! ```
//!
//! Declare [builtin_pack!] from reachable common initialization code.
//! Supply files under `resources/resourcepacks/extra/data/<namespace>/`,
//! `resources/resourcepacks/extra/assets/<namespace>/`, or both. Use your
//! mod ID and a single path segment of at most 64 bytes. The framework
//! writes each pack's `pack.mcmeta` and registers packs in ID order.
//!
//! `Optional` starts disabled. `DefaultEnabled` starts enabled and users can
//! disable it. `AlwaysEnabled` requires it. Existing saves and client choices
//! can override defaults. Use overlays for conditional layers of the base
//! mod pack. Built-in packs have their own roots, kept out of datagen exports.
//!
//! # Conditional pack overlays
//!
//! [pack_overlays!] writes the root `pack.mcmeta`. Declare all directories
//! together in load order. The first argument must be your mod ID.
//!
//! ```
//! use fabric::content::pack_overlays;
//! pack_overlays!("amber",
//!     "silver_compat" => AllMods("silver"),
//!     "fallback" => NoMods("silver", "gold"),
//! );
//! ```
//!
//! Supply files under `resources/silver_compat/data/amber/...` or
//! `resources/fallback/assets/amber/...`. Keep at least one ordinary
//! file in the corresponding base `resources/data/<namespace>/` or
//! `resources/assets/<namespace>/` tree. Use 1–64 distinct directory names
//! starting with a lowercase letter, followed by lowercase letters,
//! digits, underscores or hyphens (64 bytes total). Reserve `data`, `assets`,
//! `meta-inf`, `natives` and `resourcepacks`. Omit authored `pack.mcmeta`.
//! Pack selection precedes registry access, so compose only `AllMods`,
//! `AnyMods` and `NoMods` with `All`, `Any` and `Not`. Authored overlay
//! files stay in the JAR and are excluded from the Rust data generator.
//!
//! # Advancements and load conditions
//!
//! [advancement!] packages named criteria for Minecraft to evaluate. Each
//! inner list is an alternative group. The player must satisfy all groups.
//! Omit `requirements` to require every criterion separately.
//!
//! ```no_run
//! use fabric::content::advancement;
//!
//! advancement!("amber:prospector",
//!     criteria = {
//!         mined: HasItem("amber:gem"),
//!         traded: HasItem("minecraft:emerald"),
//!         built: Places("amber:block"),
//!     },
//!     requirements = [[mined, traded], [built]],
//!     icon = "amber:gem", title = "Prospector", description = "Collect a gem and build",
//!     frame = Goal, recipes = ["amber:press"], experience = 5,
//!     when = AllMods("amber"),
//! );
//! ```
//!
//! Triggers take one qualified resource ID. `HasItem`, `Consumes` and `Places`
//! also accept tags. Use `Kills` for an entity type, `EntersDimension` for a
//! dimension and `Unlocks` for a recipe. `Tick` and `Impossible` have no
//! arguments. The latter is useful for command-awarded criteria.
//!
//! Omit the display fields for a hidden advancement or supply all three
//! of `icon`, `title` and `description`. Optional display fields include
//! `title_key` and `description_key` for translations with literal fallbacks,
//! `background`, `frame` (`Task`, `Goal`, `Challenge`), and the boolean flags
//! `toast`, `announce` and `hidden`. Use `parent` for a parent advancement ID.
//!
//! Both [recipe!] and [advancement!] accept `when = AllMods("mod_a", "mod_b")`,
//! `AnyMods(...)` or `NoMods(...)`. The Fabric API resource conditions module
//! must be installed to evaluate these on data reload. The condition also
//! covers any generated recipe unlock. Keep referenced IDs available whenever
//! the condition holds, including parents and rewards.
//!
//! Compose conditions with `All(...)`, `Any(...)` and `Not(condition)`.
//! For example, only load a recipe and its unlock when its optional item
//! exists and its crafting tag is defined.
//!
//! ```
//! use fabric::content::recipe;
//! recipe!(
//!     "amber:polish",
//!     when = All(
//!         RegistryContains("minecraft:item", "extras:polish"),
//!         TagsExist("minecraft:item", "amber:rough"),
//!     ),
//!     ingredients = ["#amber:rough", "minecraft:flint"],
//!     result = "extras:polish",
//!     unlock = "minecraft:flint",
//! );
//! ```
//!
//! Use full registry IDs followed by one or more entry or tag IDs without
//! a `#` prefix. All must exist. A defined tag may be empty. Use
//! `FeaturesEnabled("minecraft:vanilla")` to check enabled feature flags.
//! The limits are eight levels, 64 predicates and 64 IDs per predicate.

/// Opt into Fabric's dedicated data-generation launcher.
///
/// The Rust packager forms a provider from reachable data declarations.
/// Generation needs no game handles, a running client or a second native
/// callback. The entrypoint is independent of the ordinary initializer.
///
/// ```
/// use fabric::content::{DataGenerator, item_tag};
///
/// fn declare() {
///     DataGenerator::server_pack();
///     item_tag!("amber:materials", values = ["minecraft:amethyst_shard"]);
/// }
/// ```
pub struct DataGenerator;
impl DataGenerator {
    /// Export all server data generated from this crate's declarations,
    /// including mining tags. Call in reachable common initialization code.
    /// Repeated requests select one provider. Packaging rejects an empty
    /// selection. Authored files under `resources` are never copied.
    ///
    /// Use a dedicated output directory. Minecraft may delete stale files.
    #[inline]
    pub fn server_pack() {
        if !fabric_bindings::CONTENT_DATAGEN {
            let _ = fabric_bindings::omitted::<()>("__rustfabric_use_v2[content.datagen]__");
        }
    }
}

pub mod attachment;
mod food;
pub use food::Food;
pub mod creative;
pub mod sound;
pub use sound::SoundKey;
pub mod tables;
pub use creative::{TabPlacement, TabVisibility};
pub use tables::{FireKey, GameEventKey, LootTableKey, VillagerProfessionKey};
pub mod component;
pub use component::{ComponentOwner, ComponentValue, ItemComponent};
mod dimension;
pub use dimension::DimensionKey;
pub mod worldgen;
pub use worldgen::{BiomePatch, BiomeSelector, BiomeSpawns, PlacedFeatureKey};
pub mod fluid;
pub mod inventory;
pub mod lookup;
pub mod registry_sync;
pub mod resource;
mod storage;
pub mod tags;
pub use attachment::{
    AttachmentChange, AttachmentObserver, AttachmentOptions, AttachmentTarget, AttachmentValue,
    EntityAttachment,
};
pub use tags::{EntryKey, TagKey};
mod batch;
pub mod protocol;
pub mod reload;
pub use reload::{DataError, DataLayer, DataSnapshot, ServerData};

pub mod rules;
pub use rules::{GameRule, GameRuleBuilder, RuleCategory, RuleTarget, RuleUpdate, RuleValue};
mod menu;
pub use menu::{MenuKey, MenuPayload, MenuSlot, MenuViewer, SimpleMenu};
mod block_entity;
pub use block_entity::{BlockEntity, BlockTick};
fabric_bindings::if_content_block_switch! {
    #[doc(hidden)]
    pub use block::switch_block;
}
fabric_bindings::if_content_block_tick! {
    #[doc(hidden)]
    pub use block_entity::tick_block;
}
pub use block::{
    Block, BlockKey, BlockSound, BlockSwitch, BlockUse, MineableBlockKey, SwitchState,
};
fabric_bindings::if_content_block_use! {
    #[doc(hidden)]
    pub use block::use_block;
}
pub use fabric_macros::{
    advancement, block, block_tag, builtin_pack, flat_dimension, item, item_tag, loot_table, mob,
    ore, pack_overlays, recipe, surface_scatter,
};

mod block;
pub mod mob;
mod phase;
#[cfg(test)]
mod tests;

use crate::minecraft::{InteractionHand, InteractionResult, Level, Player};
use std::fmt;

/// Synchronous vanilla item use. Both live views expire with this call.
/// Minecraft invokes this on both sides. Check `level.is_client_side()`
/// before performing authoritative changes.
pub type Use = for<'frame, 'local> fn(
    &Player<'frame, 'local>,
    &Level<'frame, 'local>,
    InteractionHand,
) -> crate::Result<InteractionResult>;

/// A creative tab registry key. Modded tabs need not exist at item registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreativeTab(&'static str);

impl CreativeTab {
    pub const BUILDING_BLOCKS: Self = Self("minecraft:building_blocks");
    pub const INGREDIENTS: Self = Self("minecraft:ingredients");
    pub const TOOLS_AND_UTILITIES: Self = Self("minecraft:tools_and_utilities");
    pub const COMBAT: Self = Self("minecraft:combat");
    pub const FOOD_AND_DRINKS: Self = Self("minecraft:food_and_drinks");

    pub fn parse(name: &'static str) -> Result<Self, RegistrationError> {
        ItemKey::parse(name).map(|id| Self(id.as_str()))
    }
}

/// A validated, fully qualified identifier. This borrows only Rust text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ItemKey<'a>(&'a str);

impl<'a> ItemKey<'a> {
    /// Parse `namespace:path`. Require nonempty path segments usable by assets.
    pub fn parse(name: &'a str) -> Result<Self, RegistrationError> {
        let valid = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b);
        let Some((namespace, path)) = name.split_once(':') else {
            return Err(RegistrationError::InvalidKey);
        };
        if namespace.is_empty()
            || !namespace.bytes().all(valid)
            || !path
                .split('/')
                .all(|part| !matches!(part, "" | "." | "..") && part.bytes().all(valid))
        {
            return Err(RegistrationError::InvalidKey);
        }
        Ok(Self(name))
    }

    pub const fn as_str(self) -> &'a str {
        self.0
    }

    /// Reserve an item in the namespace declared by `#[fabric::init]`.
    ///
    /// Call only from `ModInitializer::on_initialize` on its calling thread.
    /// The factory runs synchronously without a registry borrow. Use
    /// `key.register(Item::new)` for vanilla defaults. The combined registration
    /// descriptor is bounded to 64 KiB per mod. A collision with a live game
    /// entry fails Fabric startup rather than replacing the existing item.
    pub fn register(self, factory: impl FnOnce() -> Item) -> Result<Self, RegistrationError> {
        if !fabric_bindings::CONTENT_ITEMS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.items]__");
            // Keep the uncalled factory reachable, including its optional
            // callbacks, so discovery sees bindings used inside it.
            std::hint::black_box(&factory as &dyn FnOnce() -> Item);
            // Keep subsequent registrations visible to discovery under fat LTO.
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        phase::register(self, factory)?;
        Ok(self)
    }
}

/// The four vanilla rarity values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Rarity {
    Common = 1,
    Uncommon = 2,
    Rare = 3,
    Epic = 4,
}

/// A plain item's construction settings. Omitted fields keep the game's defaults.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Item {
    food: Option<Food>,
    stack: Option<u8>,
    durability: Option<i32>,
    rarity: Option<Rarity>,
    fire_resistant: bool,
    use_item: Option<Use>,
    tab: Option<CreativeTab>,
    block_item: bool,
    egg: Option<mob::MobKey<'static>>,
}

impl Default for Item {
    fn default() -> Self {
        Self::new()
    }
}

impl Item {
    pub const fn new() -> Self {
        Self {
            food: None,
            stack: None,
            durability: None,
            rarity: None,
            fire_resistant: false,
            use_item: None,
            tab: None,
            block_item: false,
            egg: None,
        }
    }

    /// Set the maximum stack size (1–99). Damageable items must stack to one.
    pub const fn stacks_to(mut self, count: u8) -> Self {
        self.stack = Some(count);
        self
    }

    /// Make this item damageable. Positive durability implies a stack size of one.
    pub const fn durability(mut self, uses: i32) -> Self {
        self.durability = Some(uses);
        self
    }

    pub const fn rarity(mut self, rarity: Rarity) -> Self {
        self.rarity = Some(rarity);
        self
    }

    pub const fn fire_resistant(mut self) -> Self {
        self.fire_resistant = true;
        self
    }

    /// Override the item's right-click action. Applies only to this item.
    pub fn on_use(mut self, handler: Use) -> Self {
        if !fabric_bindings::CONTENT_ITEM_USE {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.item_use]__");
            std::hint::black_box(handler);
        }
        self.use_item = Some(handler);
        self
    }

    /// Append this item to one creative tab when Fabric populates its contents.
    pub fn creative_tab(mut self, tab: CreativeTab) -> Self {
        if !fabric_bindings::CONTENT_CREATIVE {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.creative]__");
        }
        self.tab = Some(tab);
        self
    }

    /// Create a vanilla spawn egg, including dispenser support. The mob
    /// must have been registered earlier in this initializer. An egg has its
    /// own use behavior and cannot also override it with [Item::on_use].
    pub fn spawn_egg(mut self, mob: mob::MobKey<'static>) -> Self {
        if !fabric_bindings::CONTENT_SPAWN_EGG {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.spawn_egg]__");
        }
        self.egg = Some(mob);
        self
    }

    fn validate(self) -> Result<(), RegistrationError> {
        if let Some(food) = self.food {
            if self.use_item.is_some()
                || self.egg.is_some()
                || self.block_item
                || self.durability.is_some()
            {
                return Err(RegistrationError::IncompatibleFood);
            }
            food.validate()?;
        }
        if self.block_item && (self.use_item.is_some() || self.egg.is_some()) {
            return Err(RegistrationError::IncompatibleBlockItem);
        }
        if let Some(key) = self.egg {
            if self.use_item.is_some() {
                return Err(RegistrationError::IncompatibleSpawnEgg);
            }
            if !mob::declared(key) {
                return Err(RegistrationError::UnregisteredMob);
            }
        }
        if let Some(count) = self.stack
            && !(1..=99).contains(&count)
        {
            return Err(RegistrationError::InvalidStackSize);
        }
        if let Some(uses) = self.durability {
            if uses <= 0 {
                return Err(RegistrationError::InvalidDurability);
            }
            if self.stack.is_some_and(|count| count != 1) {
                return Err(RegistrationError::StackableDamageable);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistrationError {
    InvalidKey,
    InvalidProtocol,
    OutsideInitializer,
    ForeignNamespace,
    Duplicate,
    InvalidSaturation,
    InvalidEatingDuration,
    IncompatibleFood,
    InvalidStackSize,
    InvalidDurability,
    StackableDamageable,
    DescriptorFull,
    IncompatibleBlockItem,
    UnregisteredBlock,
    InvalidFluidSettings,
    InvalidItemFluid,
    InvalidMenu,
    InvalidTabTitle,
    InvalidSoundRange,
    InvalidGameEvent,
    InvalidTableRule,
    IncompatibleFireBlock,
    IncompatibleWeathering,
    InvalidTabItems,
    InvalidRuleRange { default: i32, min: i32, max: i32 },
    IncompatibleSwitch,
    InvalidBiomeSpawn,
    InvalidBiomePatch,
    InvalidBlockSettings,
    IncompatibleSpawnEgg,
    UnregisteredMob,
}

impl fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use RegistrationError::*;
        f.write_str(match self {
            InvalidBiomeSpawn => "use a creature probability in 0..=0.9999999 or finite nonnegative charge and energy budget",
            InvalidBiomePatch => "supply a nonempty biome change with a finite temperature and downfall in 0..=1",
            InvalidKey => "expected a lowercase namespaced identifier",
            InvalidProtocol => "expected a protocol name and version or an ordering anchored at a built-in namespace",
            OutsideInitializer => "register content on the common initializer thread",
            ForeignNamespace => "the namespace must match the mod ID",
            Duplicate => "duplicate registration in this registry",
            InvalidSaturation => "food requires a finite nonnegative saturation modifier and result",
            InvalidEatingDuration => "food requires at least one tick to consume",
            IncompatibleFood => "food conflicts with a custom use action, egg, block item or durability",
            InvalidStackSize => "expected an item stack size from 1 to 99",
            InvalidDurability => "expected positive item durability",
            StackableDamageable => "a damageable item must have a stack size of one",
            IncompatibleBlockItem => "a block item cannot override use or act as a spawn egg",
            UnregisteredBlock => "register this block before its item or provider",
            InvalidFluidSettings => "expected delay 1–255, decay 1–7, slope 1–4 and light 0–15",
            InvalidItemFluid => {
                "expected distinct nonempty items and a positive fluid amount fitting a Java long"
            }
            InvalidTabTitle => "expected a nonempty creative title key without whitespace or control characters, up to 1024 UTF-8 bytes",
            InvalidSoundRange => "expected a finite positive fixed sound range",
            InvalidGameEvent => "expected a positive event radius and optional vibration frequency in 1..=15",
            InvalidTableRule => "expected a distinct, acyclic conversion or a path override",
            IncompatibleFireBlock => "a fire block cannot also have a switch, use callback, weathering or block entity",
            IncompatibleWeathering => "a weathering block cannot also have a switch, use callback or block entity",
            InvalidTabItems => "expected a nonempty list of distinct creative tab items",
            InvalidMenu => {
                "menus require one to six rows and a nonempty title of at most 1024 UTF-8 bytes"
            }
            InvalidRuleRange { default,min,max } => return write!(f,"invalid game rule default {default} or range {min}..={max}, expected min < max and an in-range default"),
            IncompatibleSwitch => "a switch cannot have both built-in switching and a separate use callback or block entity",
            InvalidBlockSettings => "invalid block strength, blast resistance or light level",
            IncompatibleSpawnEgg => "a spawn egg cannot override item use",
            UnregisteredMob => "register this mob before its spawn egg or provider",
            DescriptorFull => "registration data exceed the 64 KiB limit",
        })
    }
}

impl std::error::Error for RegistrationError {}

#[doc(hidden)]
pub fn initialize(entries: &fabric_runtime::Entries, kind: i32, id: &'static str) -> i32 {
    if kind == 2 {
        let init = || {
            let run = || fabric_runtime::initialize(entries, kind);
            if fabric_bindings::CLIENT_PLAY {
                crate::server::play::client::initialize(run)
            } else {
                run()
            }
        };
        let client = || {
            if fabric_bindings::CLIENT_KEYS {
                crate::client::keys::initialize(id, init)
            } else {
                init()
            }
        };
        return if fabric_bindings::MODEL_MODIFIERS {
            crate::events::models::initialize(client)
        } else {
            client()
        };
    }
    if kind != 1
        || !(fabric_bindings::CONTENT_ITEMS
            || fabric_bindings::CONTENT_MOBS
            || fabric_bindings::CONTENT_CUSTOM_FLUIDS
            || fabric_bindings::CONTENT_ITEM_FLUIDS
            || fabric_bindings::CONTENT_PROVIDERS
            || fabric_bindings::CONTENT_COMPONENTS
            || fabric_bindings::PROTOCOL_INSTALL
            || fabric_bindings::CONTENT_BIOME_FEATURES
            || fabric_bindings::CONTENT_ATTACHMENTS
            || fabric_bindings::CONTENT_CREATIVE_TABS
            || fabric_bindings::CONTENT_REGISTRY_SYNC
            || fabric_bindings::CONTENT_RULES
            || fabric_bindings::CONTENT_MENUS
            || fabric_bindings::CONTENT_REGISTRY_TABLES
            || fabric_bindings::CONTENT_BLOCKS)
    {
        return fabric_runtime::initialize(entries, kind);
    }
    fabric_runtime::contain_unwind(|| {
        let run = || {
            let init = || {
                let main = || {
                    let run = || {
                        let main = || fabric_runtime::initialize(entries, kind);
                        if fabric_bindings::CONTENT_REGISTRY_TABLES {
                            tables::initialize(id, main)
                        } else {
                            main()
                        }
                    };
                    if fabric_bindings::CONTENT_CREATIVE_TABS {
                        creative::initialize(id, run)
                    } else {
                        run()
                    }
                };
                if fabric_bindings::CONTENT_REGISTRY_SYNC {
                    registry_sync::initialize(main)
                } else {
                    main()
                }
            };
            if fabric_bindings::CONTENT_RULES {
                rules::initialize(id, init)
            } else {
                init()
            }
        };
        let items = || {
            if fabric_bindings::CONTENT_ITEMS {
                phase::initialize(id, run)
            } else {
                run()
            }
        };
        let mobs = || {
            if fabric_bindings::CONTENT_MOBS {
                mob::initialize(id, items)
            } else {
                items()
            }
        };
        let blocks = || {
            if fabric_bindings::CONTENT_BLOCKS {
                block::initialize(id, mobs)
            } else {
                mobs()
            }
        };
        let menus = || {
            if fabric_bindings::CONTENT_MENUS {
                menu::initialize(id, blocks)
            } else {
                blocks()
            }
        };
        let components = || {
            if fabric_bindings::CONTENT_COMPONENTS {
                component::initialize(id, menus)
            } else {
                menus()
            }
        };
        let protocols = || {
            if fabric_bindings::PROTOCOL_INSTALL {
                protocol::initialize(id, components)
            } else {
                components()
            }
        };
        let features = || {
            if fabric_bindings::CONTENT_BIOME_FEATURES {
                worldgen::initialize(id, protocols)
            } else {
                protocols()
            }
        };
        let attachments = || {
            if fabric_bindings::CONTENT_ATTACHMENTS {
                attachment::initialize(id, features)
            } else {
                features()
            }
        };
        let providers = || {
            if fabric_bindings::CONTENT_PROVIDERS {
                lookup::initialize(id, attachments)
            } else {
                attachments()
            }
        };
        let fluids = || {
            if fabric_bindings::CONTENT_CUSTOM_FLUIDS {
                fluid::initialize_fluids(id, providers)
            } else {
                providers()
            }
        };
        if fabric_bindings::CONTENT_ITEM_FLUIDS {
            fluid::initialize(id, fluids)
        } else {
            fluids()
        }
    })
    .unwrap_or(-2)
}

#[doc(hidden)]
pub fn components(out: &mut [u8]) -> i32 {
    component::take(out)
}

#[doc(hidden)]
pub fn biome_features(out: &mut [u8]) -> i32 {
    worldgen::take(out)
}

#[doc(hidden)]
pub fn attachments(out: &mut [u8]) -> i32 {
    attachment::take(out)
}

#[doc(hidden)]
pub fn rule_descriptors(out: &mut [u8]) -> i32 {
    rules::take(out)
}

#[doc(hidden)]
pub fn menus(out: &mut [u8]) -> i32 {
    menu::take(out)
}

#[doc(hidden)]
pub fn blocks(out: &mut [u8]) -> i32 {
    block::take(out)
}

#[doc(hidden)]
pub fn items(out: &mut [u8]) -> i32 {
    phase::take(out)
}

fabric_bindings::if_content_item_use! {
    #[doc(hidden)]
    pub fn use_item<'local>(
        java: &mut crate::java::Java<'_, 'local>,
        slot: i32,
        player: crate::java::JObject<'local>,
        level: crate::java::JObject<'local>,
        hand: i32,
    ) -> crate::Result<i32> {
        use fabric_bindings::{Context, raw};
        let use_item = phase::handler(slot).ok_or(crate::FabricError::WrongObjectType)?;
        if player.is_null() || level.is_null() {
            return Err(crate::FabricError::NullPtr("item use"));
        }
        let player = java.env.cast_local::<raw::Player>(player)?;
        let level = java.env.cast_local::<raw::Level>(level)?;
        let bridge = java.env.new_local_ref(java.bridge)?;
        let frame = Context::new(java.env, bridge, false);
        let player = Player::new(&frame, player);
        let level = Level::new(&frame, level);
        Ok(use_item(&player, &level, InteractionHand::from_ordinal(hand))? as i32)
    }
}
