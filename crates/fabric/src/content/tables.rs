//! Write Fabric content registries during common initialization. Entries refer
//! to keys in this mod's namespace except for explicit target professions.
//! Resolution takes place after registering
//! the mod's blocks and items, before gameplay or the first registry snapshot.
//!
//! ```no_run
//! use fabric::content::{Block, BlockKey, RegistrationError, tables::{CopperAge, LandPath}};
//!
//! fn register() -> Result<(), RegistrationError> {
//!     let bright = BlockKey::parse("amber:bright")?
//!         .register(Block::new().weathering(CopperAge::Unaffected))?;
//!     let dull = BlockKey::parse("amber:dull")?
//!         .register(Block::new().weathering(CopperAge::Exposed))?;
//!     bright.oxidizes_to(dull)?;
//!     dull.land_path(Some(LandPath::Sticky), None)?;
//!     Ok(())
//! }
//! ```
use super::{BlockKey, ItemKey, RegistrationError, batch::Batch};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

mod copper;
pub use copper::CopperStages;

/// The vanilla weathering age used when counting nearby copper blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CopperAge {
    Unaffected = 0,
    Exposed = 1,
    Weathered = 2,
    Oxidized = 3,
}

/// Land path classifications. The wire uses explicit tags, independent
/// of the game's enum ordinals. Use `None` to retain vanilla classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum LandPath {
    Blocked = 1,
    Open = 2,
    Walkable = 3,
    WalkableDoor = 4,
    DropDown = 5,
    PowderSnow = 6,
    OnTopOfPowderSnow = 7,
    Fence = 8,
    Lava = 9,
    Water = 10,
    WaterBorder = 11,
    Rail = 12,
    UnpassableRail = 13,
    FireInNeighbor = 14,
    Fire = 15,
    DamagingInNeighbor = 16,
    Damaging = 17,
    DoorOpen = 18,
    DoorWoodClosed = 19,
    DoorIronClosed = 20,
    Breach = 21,
    Leaves = 22,
    Sticky = 23,
    AvoidInAir = 24,
    DamageCautious = 25,
    OnTopOfDropDown = 26,
    BigMobsCloseToDanger = 27,
}

/// A registered path provider can choose to delegate one particular query
/// to Minecraft by returning None. Vanilla means no provider is installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathDecision {
    Vanilla,
    Static(Option<LandPath>),
    Dynamic(Option<LandPath>),
}

impl PathDecision {
    fn decode(bits: i32) -> crate::Result<Option<Self>> {
        use jni::errors::Error;
        let path = match bits & 255 {
            0 => None,
            1 => Some(LandPath::Blocked),
            2 => Some(LandPath::Open),
            3 => Some(LandPath::Walkable),
            4 => Some(LandPath::WalkableDoor),
            5 => Some(LandPath::DropDown),
            6 => Some(LandPath::PowderSnow),
            7 => Some(LandPath::OnTopOfPowderSnow),
            8 => Some(LandPath::Fence),
            9 => Some(LandPath::Lava),
            10 => Some(LandPath::Water),
            11 => Some(LandPath::WaterBorder),
            12 => Some(LandPath::Rail),
            13 => Some(LandPath::UnpassableRail),
            14 => Some(LandPath::FireInNeighbor),
            15 => Some(LandPath::Fire),
            16 => Some(LandPath::DamagingInNeighbor),
            17 => Some(LandPath::Damaging),
            18 => Some(LandPath::DoorOpen),
            19 => Some(LandPath::DoorWoodClosed),
            20 => Some(LandPath::DoorIronClosed),
            21 => Some(LandPath::Breach),
            22 => Some(LandPath::Leaves),
            23 => Some(LandPath::Sticky),
            24 => Some(LandPath::AvoidInAir),
            25 => Some(LandPath::DamageCautious),
            26 => Some(LandPath::OnTopOfDropDown),
            27 => Some(LandPath::BigMobsCloseToDanger),
            _ => return Err(Error::WrongObjectType),
        };
        match bits >> 8 {
            0 if bits == 0 => Ok(None),
            1 if path.is_none() => Ok(Some(Self::Vanilla)),
            2 => Ok(Some(Self::Static(path))),
            3 => Ok(Some(Self::Dynamic(path))),
            _ => Err(Error::WrongObjectType),
        }
    }
}

/// Ask Fabric about a block's current path classification, optionally as
/// a neighbor. The provider sees the live state once, on the server thread.
/// Returns None for an unloaded or out-of-bounds position. Does not run the
/// game's fallback pathfinding or simulate an entity's navigation.
pub fn land_path_at(
    level: &impl super::lookup::LookupLevel,
    at: crate::server::blocks::BlockPos,
    neighbor: bool,
) -> crate::Result<Option<PathDecision>> {
    use jni::{JValue, jni_sig, jni_str};
    if !fabric_bindings::CONTENT_PATH_READ {
        return fabric_bindings::omitted("__rustfabric_use_v2[content.path_read]__");
    }
    level.access_level(|java, world| {
        PathDecision::decode(
            java.env
                .call_static_method(
                    java.bridge,
                    jni_str!("landPathAt"),
                    jni_sig!("(Ljava/lang/Object;IIIZ)I"),
                    &[
                        JValue::Object(world),
                        JValue::Int(at.x),
                        JValue::Int(at.y),
                        JValue::Int(at.z),
                        JValue::Bool(neighbor),
                    ],
                )?
                .i()?,
        )
    })
}

/// Registry values, not percentages. Includes tag reloads and vanilla defaults.
/// Zero for both values means the block does not burn in this fire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FireOdds {
    pub ignite: i32,
    pub burn: i32,
}

impl BlockKey<'_> {
    /// Query this block in the default fire table (None) or in a named fire
    /// block's table. Returns None for an unknown block or a non-fire key.
    /// This is a registry read, independent of weather and block state.
    pub fn fire_odds(
        self,
        level: &impl super::lookup::LookupLevel,
        fire: Option<BlockKey<'_>>,
    ) -> crate::Result<Option<FireOdds>> {
        use jni::{
            JValue,
            errors::Error,
            jni_sig, jni_str,
            objects::{Auto, JIntArray},
        };
        if !fabric_bindings::CONTENT_FIRE_READ {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.fire_read]__");
        }
        level.access_level(|java, world| {
            let target = Auto::new(java.env.new_string(self.as_str())?);
            let source = Auto::new(java.env.new_string(fire.map_or("", BlockKey::as_str))?);
            let value = java
                .env
                .call_static_method(
                    java.bridge,
                    jni_str!("fireOdds"),
                    jni_sig!("(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;)[I"),
                    &[
                        JValue::Object(world),
                        JValue::Object(&target),
                        JValue::Object(&source),
                    ],
                )?
                .l()?;
            if value.is_null() {
                return Ok(None);
            }
            let array = Auto::new(java.env.cast_local::<JIntArray>(value)?);
            if array.len(java.env)? != 2 {
                return Err(Error::WrongObjectType);
            }
            let mut odds = [0; 2];
            array.get_region(java.env, 0, &mut odds)?;
            let [ignite, burn] = odds;
            Ok(Some(FireOdds { ignite, burn }))
        })
    }
}

/// Immutable inputs to a dynamic land path classification. This can be called
/// during pathfinding on a different thread and holds no live game references.
#[derive(Clone, Copy, Debug)]
pub struct LandPathQuery {
    /// Current block being classified.
    pub position: crate::server::blocks::BlockPos,
    pub min_y: i32,
    pub height: i32,
    /// Emitted light of the supplied block state, in 0..=15.
    pub light_emission: u8,
    /// True when classifying a block adjacent to the path.
    pub neighbor: bool,
}

type Classifier = fn(LandPathQuery) -> Option<LandPath>;

#[derive(Default)]
struct Rules {
    owner: &'static str,
    paths: Vec<Classifier>,
    fires: BTreeSet<(Box<str>, u8, Box<str>)>,
    gifts: BTreeSet<Box<str>>,
    families: BTreeSet<Box<str>>,
    links: [Links; SOUND as usize + 1],
}

#[derive(Default)]
struct Links {
    entries: BTreeMap<Box<str>, Box<str>>,
    incoming: BTreeSet<Box<str>>,
}

thread_local! {
    static BATCH: Batch = const { Batch::new() };
    static RULES: RefCell<Option<Rules>> = const { RefCell::new(None) };
}

// Publish classifiers only after a successful initializer and a complete drain.
// Registration order in the batch gives the Java and native tables the same slots.
thread_local! {
    static PENDING: RefCell<Vec<Classifier>> = const { RefCell::new(Vec::new()) };
}
static PATHS: std::sync::OnceLock<Box<[Classifier]>> = std::sync::OnceLock::new();

pub(super) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    Batch::initialize(&BATCH, owner, b"RFC2", || {
        RULES.set(Some(Rules {
            owner,
            ..Rules::default()
        }));
        let status = run();
        let registered = RULES.take();
        if fabric_bindings::CONTENT_DYNAMIC_PATH && status >= 0 {
            PENDING.set(registered.unwrap().paths);
        }
        status
    })
}

#[doc(hidden)]
pub fn take(out: &mut [u8]) -> i32 {
    let n = BATCH.with(|b| b.take(out));
    if fabric_bindings::CONTENT_DYNAMIC_PATH && n >= 0 {
        let pending = PENDING.take();
        if !pending.is_empty() && PATHS.set(pending.into_boxed_slice()).is_err() {
            return -1;
        }
    }
    n
}

fabric_bindings::if_content_dynamic_path! {
    #[doc(hidden)]
    pub fn land_path(slot:i32,x:i32,y:i32,z:i32,min_y:i32,height:i32,flags:i32)->i32 {
        let Some(callback) = PATHS.get().and_then(|callbacks| callbacks.get(slot as usize)) else {
            return -1;
        };
        if !(0..=31).contains(&flags) || height<=0 {
            return -1;
        }
        callback(LandPathQuery {
            position:crate::server::blocks::BlockPos::new(x,y,z),
            min_y,
            height,
            light_emission:(flags & 15) as u8,
            neighbor: flags & 16 != 0,
        }).map_or(0,|path|path as i32)
    }
}

const FIRE: u8 = 1;
const PATH: u8 = 2;
const FIRE_TAG: u8 = 9;
const SOUND: u8 = 12;

pub(super) fn sound(name: &str, range: [u8; 4]) -> Result<(), RegistrationError> {
    record(name, SOUND, &range, None)
}

const DYNAMIC: u8 = 8;
const NEXT: u8 = 3;
const WAX: u8 = 4;
const FARMER: u8 = 5;
const GAME_EVENT: u8 = 6;

fn record(
    key: &str,
    op: u8,
    tail: &[u8],
    target: Option<BlockKey<'_>>,
) -> Result<(), RegistrationError> {
    use RegistrationError::*;
    RULES.with_borrow_mut(|rules| {
        let r = rules.as_mut().ok_or(OutsideInitializer)?;
        let owned = |name: &str| name.split_once(':').is_some_and(|(ns, _)| ns == r.owner);
        if !owned(key) {
            return Err(ForeignNamespace);
        }
        let index = if matches!(op, DYNAMIC | STATIC) {
            PATH
        } else {
            op
        } as usize;
        if r.links[index].entries.contains_key(key) {
            return Err(Duplicate);
        }
        let dest = target.map(BlockKey::as_str).unwrap_or_default();
        if !dest.is_empty() {
            if !owned(dest) {
                return Err(ForeignNamespace);
            }
            // A complete copper family owns both endpoints in both tables.
            if r.families.contains(key) || r.families.contains(dest) {
                return Err(Duplicate);
            }
            if r.links[index].incoming.contains(dest) {
                return Err(Duplicate);
            }
            // Oxidation chains are acyclic and may be declared in any order.
            // A waxed block is a terminal variant outside the unwaxed chain.
            let next = &r.links[NEXT as usize];
            let wax = &r.links[WAX as usize];
            if op == WAX
                && (key == dest
                    || wax.entries.contains_key(dest)
                    || wax.incoming.contains(key)
                    || next.entries.contains_key(dest)
                    || next.incoming.contains(dest))
            {
                return Err(InvalidTableRule);
            }
            if op == NEXT {
                if wax.incoming.contains(dest) || wax.incoming.contains(key) {
                    return Err(InvalidTableRule);
                }
                let mut cursor = dest;
                loop {
                    if cursor == key {
                        return Err(InvalidTableRule);
                    }
                    let Some(dst) = next.entries.get(cursor) else {
                        break;
                    };
                    cursor = dst;
                }
            }
            let n = u16::try_from(dest.len()).map_err(|_| DescriptorFull)?;
            let mut buf = n.to_be_bytes().to_vec();
            buf.extend_from_slice(dest.as_bytes());
            BATCH.with(|b| b.append_action(key, op, &buf))?;
            r.links[index].incoming.insert(dest.into());
        } else {
            BATCH.with(|b| b.append_action(key, op, tail))?;
        }
        r.links[index].entries.insert(key.into(), dest.into());
        Ok(())
    })
}

macro_rules! select {
    ($feature:ident, $key:literal) => {
        if !fabric_bindings::$feature {
            let _: crate::Result<()> =
                fabric_bindings::omitted(concat!("__rustfabric_use_v2[content.", $key, "]__"));
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
    };
}

/// All inputs to a state-only path rule. An absent LIT property differs
/// from an explicitly unlit block. Neighbor classification is independent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaticPathQuery {
    pub light_emission: u8,
    pub lit: Option<bool>,
    pub neighbor: bool,
}

const STATIC: u8 = 14;

fn state_paths(classify: impl Fn(StaticPathQuery) -> Option<LandPath>) -> [u8; 96] {
    std::array::from_fn(|index| {
        let query = StaticPathQuery {
            light_emission: (index & 15) as u8,
            neighbor: index & 16 != 0,
            lit: match index >> 5 {
                0 => None,
                1 => Some(false),
                _ => Some(true),
            },
        };
        classify(query).map_or(0, |path| path as u8)
    })
}

impl BlockKey<'_> {
    /// Register Fabric's state-only provider. During initialization the
    /// classifier runs once for each of 96 possible inputs, even combinations
    /// this block never takes. No Rust callback runs during pathfinding.
    /// Return None to delegate a state to the game. Use [Self::dynamic_land_path]
    /// for position or world bounds, or [Self::land_path] for constant paths.
    pub fn static_land_path(
        self,
        classify: impl Fn(StaticPathQuery) -> Option<LandPath>,
    ) -> Result<Self, RegistrationError> {
        select!(CONTENT_STATIC_PATH, "static_path");
        // Never hold a registration borrow while evaluating author code.
        RULES.with_borrow(|rules| {
            let rules = rules
                .as_ref()
                .ok_or(RegistrationError::OutsideInitializer)?;
            if self.as_str().split_once(':').map(|(ns, _)| ns) != Some(rules.owner) {
                return Err(RegistrationError::ForeignNamespace);
            }
            if rules.links[PATH as usize]
                .entries
                .contains_key(self.as_str())
            {
                return Err(RegistrationError::Duplicate);
            }
            Ok(())
        })?;
        let decisions = state_paths(classify);
        record(self.as_str(), STATIC, &decisions, None)?;
        Ok(self)
    }
}

#[cfg(test)]
#[test]
fn static_provider_uses_all_states_and_shares_the_path_slot() {
    use RegistrationError::Duplicate;
    let visited = std::cell::Cell::new(0);
    let paths = state_paths(|state| {
        visited.set(visited.get() + 1);
        match state.lit {
            None => None,
            Some(false) => Some(LandPath::Open),
            Some(true) if state.light_emission == 15 && state.neighbor => {
                Some(LandPath::FireInNeighbor)
            }
            Some(true) => Some(LandPath::Fire),
        }
    });
    assert_eq!(visited.get(), 96);
    assert_eq!(&paths[..32], &[0; 32]);
    assert_eq!(&paths[32..64], &[2; 32]);
    assert_eq!(&paths[64..95], &[15; 31]);
    assert_eq!(paths[95], 14);
    assert_eq!(
        initialize("a", || {
            record("a:t", STATIC, &paths, None).unwrap();
            for op in [STATIC, PATH, DYNAMIC] {
                assert_eq!(record("a:t", op, &[], None), Err(Duplicate));
            }
            -2
        }),
        -2
    );
}

impl BlockKey<'_> {
    /// Compute the classification for this block at query time. Return `None`
    /// for the game's normal rules. Only one static or dynamic declaration is
    /// allowed for a block in this mod. Keep this synchronous callback cheap.
    ///
    /// ```no_run
    /// use fabric::content::{BlockKey, RegistrationError, tables::LandPath};
    /// fn register() -> Result<(),RegistrationError> {
    ///     BlockKey::parse("amber:heater")?.dynamic_land_path(|q| {
    ///         match (q.light_emission, q.neighbor) {
    ///             (0, _) => None,
    ///             (_, true) => Some(LandPath::FireInNeighbor),
    ///             (_, false) => Some(LandPath::Fire),
    ///         }
    ///     })?;
    ///     Ok(())
    /// }
    /// ```
    pub fn dynamic_land_path(
        self,
        classify: fn(LandPathQuery) -> Option<LandPath>,
    ) -> Result<Self, RegistrationError> {
        select!(CONTENT_DYNAMIC_PATH, "dynamic_path");
        self.classifier(classify)
    }

    fn classifier(self, classify: Classifier) -> Result<Self, RegistrationError> {
        record(self.as_str(), DYNAMIC, &[], None)?;
        RULES.with_borrow_mut(|state| state.as_mut().unwrap().paths.push(classify));
        Ok(self)
    }
}

impl super::tags::TagKey<super::tags::registry::Block> {
    /// Set default fire odds for the blocks in a tag in this mod's namespace.
    /// The game re-resolves the tag on every data pack reload. A direct
    /// declaration on a block takes priority over its tags.
    pub fn flammable(&self, ignite_odds: u8, burn_odds: u8) -> Result<(), RegistrationError> {
        select!(CONTENT_FIRE_TAG, "fire_tag");
        record(self.as_str(), FIRE_TAG, &[ignite_odds, burn_odds], None)
    }
}

/// A fire block and its own Fabric flammability table. Each returned key
/// names a FireBlock constructed by this mod during common initialization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FireKey<'a>(BlockKey<'a>);

impl<'a> BlockKey<'a> {
    /// Register a vanilla FireBlock with replaceable material, no collision,
    /// instant breaking and no loot table. Supply light and sound explicitly.
    /// As with [Self::register], supply blockstate and model assets.
    pub fn register_fire(self, settings: super::Block) -> Result<FireKey<'a>, RegistrationError> {
        select!(CONTENT_FIRE_BLOCK, "fire_block");
        self.register(settings.fire()).map(FireKey)
    }
}

const CUSTOM_BLOCK: u8 = 10;
const CUSTOM_TAG: u8 = 11;

impl<'a> FireKey<'a> {
    pub const fn block(self) -> BlockKey<'a> {
        self.0
    }

    /// Set this fire's ignition and burning odds for a block in the mod.
    /// Zero for both odds disables burning even if a tag also applies.
    pub fn set_block(
        self,
        block: BlockKey<'_>,
        ignite: u8,
        burn: u8,
    ) -> Result<(), RegistrationError> {
        select!(CONTENT_FLAME_BLOCK, "flame_block");
        self.set(block.as_str(), CUSTOM_BLOCK, ignite, burn)
    }

    /// Set odds for a block tag in the mod. Fabric resolves its members
    /// after each data pack reload. Explicit block odds take priority.
    pub fn set_tag(
        self,
        tag: &super::tags::TagKey<super::tags::registry::Block>,
        ignite: u8,
        burn: u8,
    ) -> Result<(), RegistrationError> {
        select!(CONTENT_FLAME_TAG, "flame_tag");
        self.set(tag.as_str(), CUSTOM_TAG, ignite, burn)
    }

    fn set(self, target: &str, op: u8, ignite: u8, burn: u8) -> Result<(), RegistrationError> {
        use RegistrationError::*;
        RULES.with_borrow_mut(|rules| {
            let r = rules.as_mut().ok_or(OutsideInitializer)?;
            let fire = self.0.as_str();
            if [fire, target]
                .iter()
                .any(|id| id.split_once(':').map(|(ns, _)| ns) != Some(r.owner))
            {
                return Err(ForeignNamespace);
            }
            let key = (fire.into(), op, target.into());
            if r.fires.contains(&key) {
                return Err(Duplicate);
            }
            let n = u16::try_from(fire.len()).map_err(|_| DescriptorFull)?;
            let mut buf = n.to_be_bytes().to_vec();
            buf.extend_from_slice(fire.as_bytes());
            buf.extend([ignite, burn]);
            BATCH.with(|batch| batch.append_action(target, op, &buf))?;
            r.fires.insert(key);
            Ok(())
        })
    }
}

/// A data pack loot table. Resolution belongs to the active server's loot
/// registries, so a data pack can replace its contents on reload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LootTableKey<'a>(ItemKey<'a>);

impl<'a> LootTableKey<'a> {
    pub fn parse(id: &'a str) -> Result<Self, RegistrationError> {
        ItemKey::parse(id).map(Self)
    }
    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }
}

/// An existing vanilla or modded profession, identified independently of
/// the loot table registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VillagerProfessionKey<'a>(ItemKey<'a>);

impl<'a> VillagerProfessionKey<'a> {
    pub fn parse(id: &'a str) -> Result<Self, RegistrationError> {
        ItemKey::parse(id).map(Self)
    }
    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }

    /// Replace the gift for players with Hero of the Village. The profession
    /// must already exist when this mod's registrations are installed. The
    /// loot table must be in the mod namespace. As with Fabric, a later mod
    /// registering a different table for this profession wins.
    ///
    /// ```no_run
    /// use fabric::content::{LootTableKey,RegistrationError,VillagerProfessionKey};
    /// fn register()->Result<(),RegistrationError>{
    ///     VillagerProfessionKey::parse("minecraft:farmer")?
    ///         .hero_gift(LootTableKey::parse("amber:gifts/seeds")?)?;
    ///     Ok(())
    /// }
    /// ```
    pub fn hero_gift(self, table: LootTableKey<'_>) -> Result<Self, RegistrationError> {
        select!(CONTENT_HERO_GIFT, "hero_gift");
        self.declare(table)
    }

    fn declare(self, table: LootTableKey<'_>) -> Result<Self, RegistrationError> {
        const GIFT: u8 = 7;
        RULES.with_borrow_mut(|rules| {
            let rules = rules
                .as_mut()
                .ok_or(RegistrationError::OutsideInitializer)?;
            let id = table.as_str();
            if !id.split_once(':').is_some_and(|(ns, _)| ns == rules.owner) {
                return Err(RegistrationError::ForeignNamespace);
            }
            let profession = self.as_str();
            if rules.gifts.contains(profession) {
                return Err(RegistrationError::Duplicate);
            }
            let n =
                u16::try_from(profession.len()).map_err(|_| RegistrationError::DescriptorFull)?;
            let mut buf = n.to_be_bytes().to_vec();
            buf.extend_from_slice(profession.as_bytes());
            BATCH.with(|b| b.append_action(id, GIFT, &buf))?;
            rules.gifts.insert(profession.into());
            Ok(self)
        })
    }
}

/// A game event ID, distinct from a Fabric callback. Register from common
/// initialization. Emission also supports registered vanilla and modded IDs.
///
/// ```no_run
/// use fabric::content::{GameEventKey, RegistrationError};
///
/// fn register() -> Result<(), RegistrationError> {
///     GameEventKey::parse("amber:ring")?.register(16, Some(9))?;
///     Ok(())
/// }
/// ```
///
/// Include the event ID in the `minecraft:vibrations` game event tag for
/// sculk sensors. A frequency maps to comparator strength, not detection range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GameEventKey<'a>(ItemKey<'a>);

impl<'a> GameEventKey<'a> {
    pub fn parse(id: &'a str) -> Result<Self, RegistrationError> {
        ItemKey::parse(id).map(Self)
    }

    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }

    /// Register the event with a nonzero notification radius in blocks.
    /// `None` skips frequency registration. Frequencies range from 1 to 15.
    pub fn register(self, radius: u8, frequency: Option<u8>) -> Result<Self, RegistrationError> {
        select!(CONTENT_GAME_EVENT, "game_event");
        self.declare(radius, frequency)
    }

    fn declare(self, radius: u8, frequency: Option<u8>) -> Result<Self, RegistrationError> {
        if radius == 0 || frequency.is_some_and(|f| !(1..=15).contains(&f)) {
            return Err(RegistrationError::InvalidGameEvent);
        }
        record(
            self.as_str(),
            GAME_EVENT,
            &[radius, frequency.unwrap_or(0)],
            None,
        )?;
        Ok(self)
    }

    /// Emit without a source entity or affected block state on the server
    /// thread. Returns false for an unknown event, an out-of-bounds position
    /// or an unloaded origin. True confirms dispatch, not receipt by a listener.
    pub fn emit(
        self,
        level: &impl super::lookup::LookupLevel,
        at: crate::server::blocks::BlockPos,
    ) -> crate::Result<bool> {
        use jni::{JValue, errors::Error, jni_sig, jni_str, objects::Auto};
        if !fabric_bindings::CONTENT_GAME_EVENT_EMIT {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.game_event.emit.v1]__");
        }
        level.access_level(|java, world| {
            let key = Auto::new(java.env.new_string(self.as_str())?);
            let status = java
                .env
                .call_static_method(
                    java.bridge,
                    jni_str!("emitGameEvent"),
                    jni_sig!("(Ljava/lang/Object;Ljava/lang/String;III)I"),
                    &[
                        JValue::Object(world),
                        JValue::Object(&key),
                        JValue::Int(at.x),
                        JValue::Int(at.y),
                        JValue::Int(at.z),
                    ],
                )?
                .i()?;
            match status {
                1 => Ok(true),
                0 => Ok(false),
                _ => Err(Error::WrongObjectType),
            }
        })
    }
}

impl BlockKey<'_> {
    /// Vanilla fire spread and consumption odds, in that order. Neither is a percentage.
    pub fn flammable(self, ignite_odds: u8, burn_odds: u8) -> Result<Self, RegistrationError> {
        select!(CONTENT_FIRE_ODDS, "fire_odds");
        record(self.as_str(), FIRE, &[ignite_odds, burn_odds], None)?;
        Ok(self)
    }

    /// Override traversal through this block, adjacent to it, or both.
    pub fn land_path(
        self,
        here: Option<LandPath>,
        nearby: Option<LandPath>,
    ) -> Result<Self, RegistrationError> {
        select!(CONTENT_LAND_PATH, "land_path");
        if here.is_none() && nearby.is_none() {
            return Err(RegistrationError::InvalidTableRule);
        }
        record(
            self.as_str(),
            PATH,
            &[here.map_or(0, |p| p as u8), nearby.map_or(0, |p| p as u8)],
            None,
        )?;
        Ok(self)
    }

    /// Set the next stage and its reverse axe scraping operation. For natural
    /// random ticking, use [crate::content::Block::weathering] on both stages.
    pub fn oxidizes_to(self, next: BlockKey<'_>) -> Result<Self, RegistrationError> {
        select!(CONTENT_OXIDATION, "oxidation");
        record(self.as_str(), NEXT, &[], Some(next))?;
        Ok(self)
    }

    /// Register a honeycomb transformation and its inverse axe operation.
    /// The waxed block must be a separate non-weathering block.
    pub fn waxable_as(self, waxed: BlockKey<'_>) -> Result<Self, RegistrationError> {
        select!(CONTENT_WAXING, "waxing");
        record(self.as_str(), WAX, &[], Some(waxed))?;
        Ok(self)
    }
}

impl ItemKey<'_> {
    /// Allow farmer villagers to compost this item. Configure a composter
    /// chance separately in the vanilla data pack.
    pub fn villager_compostable(self) -> Result<Self, RegistrationError> {
        select!(CONTENT_FARMER_COMPOST, "farmer_compost");
        record(self.as_str(), FARMER, &[], None)?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use RegistrationError::*;

    #[test]
    fn custom_fire_scopes_targets_and_defaults_independently() {
        let a = FireKey(BlockKey::parse("rf:a").unwrap());
        let b = FireKey(BlockKey::parse("rf:b").unwrap());
        let foreign = FireKey(BlockKey::parse("other:a").unwrap());
        assert_eq!(
            a.set("rf:x", CUSTOM_TAG, 3, 9),
            Err(RegistrationError::OutsideInitializer)
        );
        assert_eq!(
            initialize("rf", || {
                assert_eq!(
                    foreign.set("rf:x", CUSTOM_TAG, 3, 9),
                    Err(RegistrationError::ForeignNamespace)
                );
                assert_eq!(
                    a.set("other:x", CUSTOM_BLOCK, 3, 9),
                    Err(RegistrationError::ForeignNamespace)
                );
                record("rf:x", FIRE, &[1, 2], None).unwrap();
                a.set("rf:x", CUSTOM_BLOCK, 0, 0).unwrap();
                a.set("rf:x", CUSTOM_TAG, 3, 9).unwrap();
                b.set("rf:x", CUSTOM_BLOCK, 4, 10).unwrap();
                assert_eq!(
                    a.set("rf:x", CUSTOM_BLOCK, 3, 9),
                    Err(RegistrationError::Duplicate)
                );
                0
            }),
            0
        );
        assert_eq!(take(&mut [0; 64]), 58);
    }

    #[test]
    fn blocks_and_tags_do_not_alias() {
        assert_eq!(
            initialize("rf", || {
                record("rf:a", FIRE_TAG, &[1, 2], None).unwrap();
                assert_eq!(
                    record("rf:a", FIRE_TAG, &[1, 2], None),
                    Err(RegistrationError::Duplicate)
                );
                assert_eq!(
                    record("other:a", FIRE_TAG, &[1, 2], None),
                    Err(RegistrationError::ForeignNamespace)
                );
                record("rf:a", FIRE, &[3, 4], None).unwrap();
                0
            }),
            0
        );
        let mut out = [0; 64];
        let n = take(&mut out);
        assert_eq!(
            &out[..n as usize],
            b"RFC2\0\x04rf:a\x09\x01\x02\0\x04rf:a\x01\x03\x04"
        );
    }

    #[test]
    fn dynamic_and_fixed_paths_share_one_slot_per_block() {
        let a = BlockKey::parse("rf:a").unwrap();
        let b = BlockKey::parse("rf:b").unwrap();
        assert_eq!(
            a.classifier(|_| None),
            Err(RegistrationError::OutsideInitializer)
        );
        assert_eq!(
            initialize("rf", || {
                a.classifier(|_| None).unwrap();
                assert_eq!(a.classifier(|_| None), Err(RegistrationError::Duplicate));
                assert_eq!(
                    record("rf:a", PATH, &[1, 0], None),
                    Err(RegistrationError::Duplicate)
                );
                record("rf:b", PATH, &[1, 0], None).unwrap();
                assert_eq!(b.classifier(|_| None), Err(RegistrationError::Duplicate));
                assert_eq!(
                    BlockKey::parse("other:c").unwrap().classifier(|_| None),
                    Err(RegistrationError::ForeignNamespace)
                );
                -1
            }),
            -1
        );
        assert_eq!(take(&mut [0; 64]), -1);
        assert!(PENDING.with_borrow(Vec::is_empty));
    }

    #[test]
    fn gifts_are_unique_per_target_not_per_table() {
        let table = LootTableKey::parse("rf:reward").unwrap();
        let villager = VillagerProfessionKey::parse("other:goldsmith").unwrap();
        assert_eq!(villager.declare(table), Err(OutsideInitializer));
        assert_eq!(
            initialize("rf", || {
                assert_eq!(
                    villager.declare(LootTableKey::parse("other:x").unwrap()),
                    Err(ForeignNamespace)
                );
                villager.declare(table).unwrap();
                assert_eq!(
                    villager.declare(LootTableKey::parse("rf:extra").unwrap()),
                    Err(Duplicate)
                );
                VillagerProfessionKey::parse("minecraft:farmer")
                    .unwrap()
                    .declare(table)
                    .unwrap();
                0
            }),
            0
        );
        let mut out = [0; 80];
        let n = take(&mut out);
        assert_eq!(&out[..n as usize],b"RFC2\0\x09rf:reward\x07\0\x0fother:goldsmith\0\x09rf:reward\x07\0\x10minecraft:farmer");
    }

    #[test]
    fn game_event_frequency_and_ownership_precede_batch_writes() {
        let key = GameEventKey::parse("rf:a").unwrap();
        assert_eq!(key.declare(1, None), Err(OutsideInitializer));
        assert_eq!(
            initialize("rf", || {
                for (radius, frequency) in
                    [(0, None), (10, Some(0)), (12, Some(16)), (1, Some(255))]
                {
                    assert_eq!(key.declare(radius, frequency), Err(InvalidGameEvent));
                }
                assert_eq!(
                    GameEventKey::parse("minecraft:step")
                        .unwrap()
                        .declare(16, Some(9)),
                    Err(ForeignNamespace)
                );
                assert_eq!(key.declare(1, Some(15)), Ok(key));
                assert_eq!(key.declare(16, None), Err(Duplicate));
                GameEventKey::parse("rf:b")
                    .unwrap()
                    .declare(255, Some(1))
                    .unwrap();
                GameEventKey::parse("rf:c")
                    .unwrap()
                    .declare(16, None)
                    .unwrap();
                0
            }),
            0
        );
        let mut out = [0; 64];
        let size = take(&mut out);
        assert_eq!(
            &out[..size as usize],
            b"RFC2\0\x04rf:a\x06\x01\x0f\0\x04rf:b\x06\xff\x01\0\x04rf:c\x06\x10\0"
        );
    }

    #[test]
    fn one_way_chains_and_ownership_are_checked_before_serializing() {
        let key = |id| BlockKey::parse(id).unwrap();
        let add = |id, next| record(id, NEXT, &[], Some(key(next)));
        assert_eq!(add("rf:a", "rf:b"), Err(OutsideInitializer));
        assert_eq!(
            initialize("rf", || {
                assert_eq!(add("rf:a", "rf:a"), Err(InvalidTableRule));
                assert_eq!(add("rf:a", "minecraft:b"), Err(ForeignNamespace));
                assert_eq!(add("other:a", "rf:b"), Err(ForeignNamespace));
                add("rf:a", "rf:b").unwrap();
                add("rf:b", "rf:c").unwrap();
                assert_eq!(add("rf:c", "rf:a"), Err(InvalidTableRule));
                assert_eq!(add("rf:a", "rf:d"), Err(Duplicate));
                assert_eq!(add("rf:d", "rf:c"), Err(Duplicate));
                record("rf:a", WAX, &[], Some(key("rf:d"))).unwrap();
                assert_eq!(add("rf:d", "rf:e"), Err(InvalidTableRule));
                assert_eq!(add("rf:c", "rf:d"), Err(InvalidTableRule));
                assert_eq!(
                    record("rf:f", WAX, &[], Some(key("rf:b"))),
                    Err(InvalidTableRule)
                );
                assert_eq!(
                    record("rf:d", WAX, &[], Some(key("rf:e"))),
                    Err(InvalidTableRule)
                );
                0
            }),
            0
        );
        let mut out = [0; 100];
        let size = take(&mut out);
        assert_eq!(
            &out[..size as usize],
            b"RFC2\0\x04rf:a\x03\0\x04rf:b\0\x04rf:b\x03\0\x04rf:c\0\x04rf:a\x04\0\x04rf:d"
        );
        assert_eq!(take(&mut out), -1);
    }

    #[test]
    fn duplicate_and_full_writes_preserve_the_last_accepted_record() {
        assert_eq!(
            initialize("rf", || {
                record("rf:a", FIRE, &[9, 40], None).unwrap();
                assert_eq!(record("rf:a", FIRE, &[1, 2], None), Err(Duplicate));
                assert_eq!(
                    record("rf:a", PATH, &vec![0; 65536], None),
                    Err(DescriptorFull)
                );
                record("rf:a", PATH, &[1, 0], None).unwrap();
                -1
            }),
            -1
        );
        assert_eq!(take(&mut [0; 50]), -1);
    }
}

#[cfg(test)]
mod read_tests {
    use super::*;
    #[test]
    fn path_provider_and_fallback_keep_distinct_values() {
        assert_eq!(PathDecision::decode(0).unwrap(), None);
        assert_eq!(
            PathDecision::decode(256).unwrap(),
            Some(PathDecision::Vanilla)
        );
        for kind in [2, 3] {
            for code in 0..=255 {
                let outcome = PathDecision::decode(kind << 8 | code);
                if code > 27 {
                    assert!(outcome.is_err());
                    continue;
                }
                let path = match outcome.unwrap() {
                    Some(PathDecision::Static(path)) if kind == 2 => path,
                    Some(PathDecision::Dynamic(path)) if kind == 3 => path,
                    _ => panic!(),
                };
                assert_eq!(path.map_or(0, |p| p as i32), code);
            }
        }
        for bad in [-1, 1, 0x101, 0x400, i32::MAX] {
            assert!(PathDecision::decode(bad).is_err());
        }
    }
}
