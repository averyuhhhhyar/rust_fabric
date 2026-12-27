//! Lazy identifiers and owned data for Rust-only lookups off the game thread.
#[cfg(feature = "parallel")]
use super::{Backing, Stored};
use super::{Frame, Inventory, ItemStack, Minecraft, MinecraftServer};
use jni::{
    Env, JValue,
    errors::{Error, Result},
    jni_sig, jni_str,
    objects::{Auto, JByteArray, JClass, JObject},
    strings::JNIStr,
};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

/// A mod-local dense index. Persist the namespaced key instead of the index.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ItemId(u32);
/// A mod-local dense index, independent of server and network numbering.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct BlockId(u32);

/// Bidirectional, immutable Rust lookup for one live registry.
#[derive(Debug)]
pub struct Registry<I> {
    keys: Vec<Arc<str>>,
    ids: HashMap<Arc<str>, I>,
}

impl<I: Copy> Registry<I> {
    #[cfg(any(rf_items, rf_blocks, test))]
    fn parse(bytes: &[u8], index: impl Fn(u32) -> I) -> Result<Self> {
        let data = std::str::from_utf8(bytes).map_err(|_| invalid())?;
        let mut keys = Vec::new();
        let mut ids = HashMap::new();
        for (n, key) in data.lines().enumerate() {
            if !key.contains(':') {
                return Err(invalid());
            }
            let key = Arc::<str>::from(key);
            let id = index(u32::try_from(n).map_err(|_| invalid())?);
            if ids.insert(Arc::clone(&key), id).is_some() {
                return Err(invalid());
            }
            keys.push(key);
        }
        if keys.is_empty() {
            return Err(invalid());
        }
        Ok(Self { keys, ids })
    }

    pub fn id(&self, key: &str) -> Option<I> {
        self.ids.get(key).copied()
    }
    pub fn keys(&self) -> impl ExactSizeIterator<Item = &str> {
        self.keys.iter().map(AsRef::as_ref)
    }
}

impl Registry<ItemId> {
    pub fn key(&self, id: ItemId) -> &str {
        &self.keys[id.0 as usize]
    }
}
impl Registry<BlockId> {
    pub fn key(&self, id: BlockId) -> &str {
        &self.keys[id.0 as usize]
    }
}

static ITEMS: OnceLock<Registry<ItemId>> = OnceLock::new();
static BLOCKS: OnceLock<Registry<BlockId>> = OnceLock::new();

// Discovery stubs do not initialize the tables. Under fat LTO a query could
// therefore fold to None, hiding a later use such as stack.item() from the
// linker. Keep the observation opaque only in the throwaway discovery build.
fn cached<I>(cache: &'static OnceLock<Registry<I>>) -> Option<&'static Registry<I>> {
    let table = cache.get();
    #[cfg(rf_probe)]
    let table = std::hint::black_box(table);
    table
}

/// Available on any thread after an item lookup or a snapshot that includes item IDs.
pub fn cached_items() -> Option<&'static Registry<ItemId>> {
    cached(&ITEMS)
}
/// Available on any thread after the first block lookup.
pub fn cached_blocks() -> Option<&'static Registry<BlockId>> {
    cached(&BLOCKS)
}

#[cfg(any(rf_items, rf_blocks, test))]
type Loading = &'static std::thread::LocalKey<std::cell::RefCell<()>>;

#[cfg(any(rf_items, rf_blocks, test))]
trait RegistryId {
    const LOADING: Loading;
}

#[cfg(any(rf_items, test))]
impl RegistryId for ItemId {
    const LOADING: Loading = {
        thread_local! { static ACTIVE: std::cell::RefCell<()> = const { std::cell::RefCell::new(()) }; }
        &ACTIVE
    };
}

#[cfg(any(rf_blocks, test))]
impl RegistryId for BlockId {
    const LOADING: Loading = {
        thread_local! { static ACTIVE: std::cell::RefCell<()> = const { std::cell::RefCell::new(()) }; }
        &ACTIVE
    };
}

// A registry callback may synchronously enter another native frame. Reject
// recurrence on this thread while allowing the other registry to initialize.
// Concurrent cold readers can both fetch, but publish only one complete table.
#[cfg(any(rf_items, rf_blocks, test))]
fn load<I: RegistryId>(
    cache: &OnceLock<Registry<I>>,
    fetch: impl FnOnce() -> Result<Registry<I>>,
) -> Result<&Registry<I>> {
    if let Some(table) = cache.get() {
        return Ok(table);
    }
    I::LOADING.with(|active| {
        let _guard = active.try_borrow_mut().map_err(|_| Error::TryLock)?;
        let registry = fetch()?;
        Ok(cache.get_or_init(|| registry))
    })
}

#[cfg(any(rf_items, rf_blocks))]
fn table<'local, I: Copy + RegistryId>(
    env: &mut Env<'local>,
    bridge: &JClass<'local>,
    cache: &'static OnceLock<Registry<I>>,
    method: &'static JNIStr,
    index: impl Fn(u32) -> I,
) -> Result<&'static Registry<I>> {
    load(cache, || {
        let data = env
            .call_static_method(bridge, method, jni_sig!("()[B"), &[])?
            .l()?;
        let array = Auto::new(env.cast_local::<JByteArray>(data)?);
        Registry::parse(&env.convert_byte_array(&*array)?, index)
    })
}

/// Share the same lazy item registry with command callbacks.
#[doc(hidden)]
pub fn command_items<'local>(
    env: &mut Env<'local>,
    bridge: &JClass<'local>,
) -> Result<&'static Registry<ItemId>> {
    #[cfg(rf_items)]
    {
        table(env, bridge, &ITEMS, jni_str!("itemKeys"), ItemId)
    }
    #[cfg(not(rf_items))]
    {
        let _ = (env, bridge);
        super::omitted("__rustfabric_use_v2[table.items]__")
    }
}

/// Share the same lazy block registry with command callbacks, which receive
/// the native bridge class directly instead of a generated event frame.
#[doc(hidden)]
pub fn command_blocks<'local>(
    env: &mut Env<'local>,
    bridge: &JClass<'local>,
) -> Result<&'static Registry<BlockId>> {
    #[cfg(rf_blocks)]
    {
        table(env, bridge, &BLOCKS, jni_str!("blockKeys"), BlockId)
    }
    #[cfg(not(rf_blocks))]
    {
        let _ = (env, bridge);
        super::omitted("__rustfabric_use_v2[table.blocks]__")
    }
}

macro_rules! registry_view {
    ($source:ident, $lookup:ident, $id:ident, $cache:ident, $method:literal,$enabled:ident) => {
        impl $source<'_, '_> {
            #[cfg(not($enabled))]
            pub fn $lookup(&self) -> Result<&'static Registry<$id>> {
                super::omitted(concat!(
                    "__rustfabric_use_v2[table.",
                    stringify!($lookup),
                    "]__"
                ))
            }
            #[cfg($enabled)]
            /// Load the namespaced registry keys on first use, including modded keys.
            pub fn $lookup(&self) -> Result<&'static Registry<$id>> {
                if let Some(table) = $cache.get() {
                    return Ok(table);
                }
                #[cfg(feature = "parallel")]
                if let Backing::Shared(proxy) = &self.inner {
                    return proxy.read($method, vec![], |objects, id| {
                        let Stored::$source(game) = &objects[id] else {
                            return Err(Error::WrongObjectType);
                        };
                        game.$lookup()
                    });
                }
                let frame = self.local()?.0;
                let mut env = frame.env_mut()?;
                table(&mut env, &frame.bridge, &$cache, jni_str!($method), $id)
            }
        }
    };
}
registry_view!(Minecraft, items, ItemId, ITEMS, "itemKeys", rf_items);
registry_view!(Minecraft, blocks, BlockId, BLOCKS, "blockKeys", rf_blocks);
registry_view!(MinecraftServer, items, ItemId, ITEMS, "itemKeys", rf_items);
registry_view!(
    MinecraftServer,
    blocks,
    BlockId,
    BLOCKS,
    "blockKeys",
    rf_blocks
);

/// An immutable point-in-time copy. All accessors are pure Rust and the value
/// can safely outlive the event, including in an asynchronous callback.
#[derive(Clone, Default)]
pub struct StackSnapshot {
    present: bool,
    #[cfg(rf_field_item)]
    item: Option<ItemId>,
    #[cfg(rf_field_count)]
    count: i32,
    #[cfg(rf_field_damage)]
    damage: i32,
    #[cfg(rf_field_max_damage)]
    max_damage: i32,
    #[cfg(rf_field_is_stackable)]
    stackable: bool,
    #[cfg(rf_field_name)]
    name: Option<Arc<str>>,
}

// The discovery pass must leave both the use marker and an unknown return
// value so a predicate cannot eliminate further field or method references.
macro_rules! snapshot_field {
    ($name:ident, $enabled:ident, $ty:ty, |$stack:ident| $read:expr) => {
        #[cfg($enabled)]
        #[inline]
        pub fn $name(&self) -> $ty {
            let $stack = self;
            $read
        }

        #[cfg(not($enabled))]
        pub fn $name(&self) -> $ty {
            let _: Result<()> = super::omitted(concat!(
                "__rustfabric_use_v2[field.",
                stringify!($name),
                "]__"
            ));
            std::hint::black_box(Default::default())
        }
    };
}

impl StackSnapshot {
    pub fn is_empty(&self) -> bool {
        !self.present
    }

    snapshot_field!(item, rf_field_item, Option<ItemId>, |s| s.item);
    snapshot_field!(count, rf_field_count, i32, |s| s.count);
    snapshot_field!(damage, rf_field_damage, i32, |s| s.damage);
    snapshot_field!(max_damage, rf_field_max_damage, i32, |s| s.max_damage);
    snapshot_field!(is_stackable, rf_field_is_stackable, bool, |s| s.stackable);
    snapshot_field!(name, rf_field_name, &str, |s| s
        .name
        .as_deref()
        .unwrap_or_default());
}

// Whole-value operations observe every column. Going through the same
// accessors keeps equality and Debug identical in both kinds of package.
impl PartialEq for StackSnapshot {
    fn eq(&self, other: &Self) -> bool {
        self.is_empty() == other.is_empty()
            && self.item() == other.item()
            && self.count() == other.count()
            && self.damage() == other.damage()
            && self.max_damage() == other.max_damage()
            && self.is_stackable() == other.is_stackable()
            && self.name() == other.name()
    }
}
impl Eq for StackSnapshot {}

impl std::fmt::Debug for StackSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StackSnapshot")
            .field("item", &self.item())
            .field("count", &self.count())
            .field("damage", &self.damage())
            .field("max_damage", &self.max_damage())
            .field("stackable", &self.is_stackable())
            .field("name", &self.name())
            .finish()
    }
}

/// Empty slots retain their original indices.
pub type InventorySnapshot = Arc<[StackSnapshot]>;

fn invalid() -> Error {
    Error::ParseFailed("invalid Rust Fabric registry or stack data".into())
}

#[cfg(any(rf_inventory, rf_stack, test))]
fn integer(bytes: &mut &[u8]) -> Result<i32> {
    let (word, rest) = bytes.split_first_chunk::<4>().ok_or_else(invalid)?;
    *bytes = rest;
    Ok(i32::from_be_bytes(*word))
}

#[cfg(any(rf_inventory, rf_stack, test))]
fn boolean(bytes: &mut &[u8]) -> Result<bool> {
    let (&value, rest) = bytes.split_first().ok_or_else(invalid)?;
    *bytes = rest;
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(invalid()),
    }
}

#[cfg(any(rf_inventory, rf_stack, test))]
struct StackReader<'a> {
    bytes: &'a [u8],
    #[cfg(rf_field_item)]
    items: &'a Registry<ItemId>,
}

#[cfg(any(rf_inventory, rf_stack, test))]
impl StackReader<'_> {
    // Keep eager initialization bounded even if the first slot is malformed.
    #[cfg(any(rf_inventory, test))]
    const EAGER_SLOTS: usize = 4096 / size_of::<StackSnapshot>();

    fn slot(&mut self) -> Result<StackSnapshot> {
        if !boolean(&mut self.bytes)? {
            return Ok(StackSnapshot::default());
        }
        Ok(StackSnapshot {
            present: true,
            #[cfg(rf_field_item)]
            item: {
                let key = u32::try_from(integer(&mut self.bytes)?).map_err(|_| invalid())?;
                if key as usize >= self.items.keys.len() {
                    return Err(invalid());
                }
                Some(ItemId(key))
            },
            #[cfg(rf_field_count)]
            count: {
                let count = integer(&mut self.bytes)?;
                if count <= 0 {
                    return Err(invalid());
                }
                count
            },
            #[cfg(rf_field_damage)]
            damage: integer(&mut self.bytes)?,
            #[cfg(rf_field_max_damage)]
            max_damage: integer(&mut self.bytes)?,
            #[cfg(rf_field_is_stackable)]
            stackable: boolean(&mut self.bytes)?,
            #[cfg(rf_field_name)]
            name: {
                let length = usize::try_from(integer(&mut self.bytes)?).map_err(|_| invalid())?;
                let (name, rest) = self.bytes.split_at_checked(length).ok_or_else(invalid)?;
                self.bytes = rest;
                Some(Arc::from(std::str::from_utf8(name).map_err(|_| invalid())?))
            },
        })
    }

    #[cfg(any(rf_stack, test))]
    fn single(mut self) -> Result<StackSnapshot> {
        // An empty stack still has one slot with a false presence byte.
        if integer(&mut self.bytes)? != 1 {
            return Err(invalid());
        }
        let value = self.slot()?;
        self.finish(value)
    }

    #[cfg(any(rf_inventory, test))]
    fn inventory(mut self) -> Result<InventorySnapshot> {
        let slots = usize::try_from(integer(&mut self.bytes)?).map_err(|_| invalid())?;
        // Every slot needs at least a presence byte.
        if slots > self.bytes.len() {
            return Err(invalid());
        }
        if slots <= Self::EAGER_SLOTS {
            let mut values: InventorySnapshot = std::iter::repeat_with(StackSnapshot::default)
                .take(slots)
                .collect();
            for value in Arc::get_mut(&mut values).ok_or_else(invalid)? {
                *value = self.slot()?;
            }
            return self.finish(values);
        }
        let mut values = Vec::with_capacity(slots);
        for _ in 0..slots {
            values.push(self.slot()?);
        }
        self.finish(values).map(InventorySnapshot::from)
    }

    fn finish<T>(self, value: T) -> Result<T> {
        if !self.bytes.is_empty() {
            return Err(invalid());
        }
        Ok(value)
    }
}

#[cfg(any(rf_inventory, rf_stack))]
fn stack_data<'local>(frame: Frame<'_, 'local>, source: &JObject<'_>) -> Result<JObject<'local>> {
    frame
        .env_mut()?
        .call_static_method(
            &frame.bridge,
            jni_str!("stackData"),
            jni_sig!("(Ljava/lang/Object;)[B"),
            &[JValue::Object(source)],
        )?
        .l()
}

// Live queries and event-entry captures use slots-v2. Only the selected
// columns are decoded, and only owned results leave this function.
#[cfg(any(rf_inventory, rf_stack))]
fn read_payload<T>(
    frame: Frame<'_, '_>,
    data: JObject<'_>,
    single: bool,
    decode: impl FnOnce(StackReader<'_>) -> Result<T>,
) -> Result<T> {
    #[cfg(rf_field_item)]
    let items = {
        let mut env = frame.env_mut()?;
        table(
            &mut env,
            &frame.bridge,
            &ITEMS,
            jni_str!("itemKeys"),
            ItemId,
        )?
    };
    let env = frame.env()?;
    let array = Auto::new(env.cast_local::<JByteArray>(data)?);
    let decode = |bytes: &[u8]| {
        decode(StackReader {
            bytes,
            #[cfg(rf_field_item)]
            items,
        })
    };
    if single && !cfg!(rf_field_name) {
        // slots-v2 has at most five integers (slot count, item, count,
        // damage and max damage) and two flags without a display name.
        let mut slot = [0_i8; 5 * size_of::<i32>() + 2];
        let len = array.len(&env)?;
        array.get_region(&env, 0, slot.get_mut(..len).ok_or_else(invalid)?)?;
        return decode(&slot.map(i8::cast_unsigned)[..len]);
    }
    decode(&env.convert_byte_array(&*array)?)
}

#[cfg(rf_inventory)]
pub(super) fn inventory_payload(
    frame: Frame<'_, '_>,
    data: JObject<'_>,
) -> Result<InventorySnapshot> {
    read_payload(frame, data, false, |reader| reader.inventory())
}

impl Inventory<'_, '_> {
    #[cfg(not(rf_inventory))]
    pub fn snapshot(&self) -> Result<InventorySnapshot> {
        super::omitted("__rustfabric_use_v2[snapshot.Inventory]__")
    }
    #[cfg(rf_inventory)]
    /// Fetch all slots in one bulk Java call. No per-slot JNI transitions.
    pub fn snapshot(&self) -> Result<InventorySnapshot> {
        #[cfg(feature = "parallel")]
        if let Backing::Shared(proxy) = &self.inner {
            return proxy.read("inventorySnapshot", vec![], |objects, id| {
                let Stored::Inventory(inventory) = &objects[id] else {
                    return Err(Error::WrongObjectType);
                };
                inventory.snapshot()
            });
        }
        let (frame, raw) = self.local()?;
        inventory_payload(frame, stack_data(frame, raw.as_ref())?)
    }
}

// Query and encode a slot in one JNI call on the live owner frame. A
// missing menu or invalid cell has no payload. The actual empty stack is
// still encoded as one slot, with the presence bit clear.
pub fn menu_slot<'local, T>(
    viewer: &super::View<'_, 'local, T>,
    key: &str,
    slot: u8,
) -> Result<Option<StackSnapshot>>
where
    T: Into<JObject<'local>> + AsRef<JObject<'local>>,
{
    #[cfg(not(rf_content_menu_slot))]
    {
        let _ = (viewer, key, slot);
        super::omitted("__rustfabric_use_v2[content.menu_slot]__")
    }
    #[cfg(rf_content_menu_slot)]
    {
        let (frame, raw) = viewer.local()?;
        let data = {
            let mut env = frame.env_mut()?;
            let name = Auto::new(env.new_string(key)?);
            env.call_static_method(
                &frame.bridge,
                jni_str!("menuSlot"),
                jni_sig!("(Ljava/lang/Object;Ljava/lang/String;I)[B"),
                &[
                    JValue::Object(raw.as_ref()),
                    JValue::Object(&name),
                    JValue::Int(slot.into()),
                ],
            )?
            .l()?
        };
        if data.is_null() {
            return Ok(None);
        }
        read_payload(frame, data, true, |reader| reader.single()).map(Some)
    }
}

impl ItemStack<'_, '_> {
    #[cfg(not(rf_stack))]
    pub fn snapshot(&self) -> Result<StackSnapshot> {
        super::omitted("__rustfabric_use_v2[snapshot.ItemStack]__")
    }
    #[cfg(rf_stack)]
    /// Capture a stack for subsequent Rust-only queries.
    pub fn snapshot(&self) -> Result<StackSnapshot> {
        #[cfg(feature = "parallel")]
        if let Backing::Shared(proxy) = &self.inner {
            return proxy.read("stackSnapshot", vec![], |objects, id| {
                let Stored::ItemStack(stack) = &objects[id] else {
                    return Err(Error::WrongObjectType);
                };
                stack.snapshot()
            });
        }
        let (frame, raw) = self.local()?;
        read_payload(frame, stack_data(frame, raw.as_ref())?, true, |reader| {
            reader.single()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_callbacks_can_read_another_table_and_retry_after_failure() -> Result<()> {
        let items = OnceLock::new();
        let blocks = OnceLock::new();
        let failed = load(&items, || {
            let nested = load(&blocks, || {
                assert!(matches!(
                    load(&items, || panic!("recursive fetch")),
                    Err(Error::TryLock)
                ));
                Registry::parse(b"demo:block\n", BlockId)
            })?;
            assert_eq!(nested.id("demo:block"), Some(BlockId(0)));
            Registry::parse(b"invalid\n", ItemId)
        });
        assert!(failed.is_err() && items.get().is_none());
        assert!(
            std::panic::catch_unwind(|| { load(&items, || panic!("interrupted registry read")) })
                .is_err()
        );
        assert!(items.get().is_none());
        let table = load(&items, || Registry::parse(b"demo:item\n", ItemId))?;
        assert_eq!(table.id("demo:item"), Some(ItemId(0)));
        ItemId::LOADING.with_borrow_mut(|_| {
            let warm = load(&items, || panic!("second fetch"))?;
            assert!(std::ptr::eq(table, warm));
            Ok(())
        })
    }

    #[test]
    fn racing_registry_readers_observe_one_complete_table() {
        use std::{sync::mpsc, time::Duration};
        let cache = &OnceLock::new();
        let (started, wait) = mpsc::channel();
        let (publish, resume) = mpsc::channel();
        let deadline = Duration::from_secs(4);
        std::thread::scope(|scope| {
            let other = scope.spawn(move || {
                load(cache, || {
                    started.send(()).unwrap();
                    resume.recv_timeout(deadline).unwrap();
                    Registry::parse(b"demo:a\n", ItemId)
                })
                .unwrap()
            });
            wait.recv_timeout(deadline).unwrap();
            let table = load(cache, || Registry::parse(b"demo:b\n", ItemId)).unwrap();
            publish.send(()).unwrap();
            assert!(std::ptr::eq(table, other.join().unwrap()));
            assert_eq!(table.keys().len(), 1);
            assert_eq!(table.key(ItemId(0)), "demo:b");
        });
    }

    #[test]
    fn namespaced_tables_reject_duplicates_and_keep_modded_keys() -> Result<()> {
        let blocks = Registry::parse(b"minecraft:stone\nexample:blue_stone\n", BlockId)?;
        assert_eq!(blocks.keys().len(), 2);
        assert_eq!(
            blocks.key(blocks.id("example:blue_stone").unwrap()),
            "example:blue_stone"
        );
        assert!(blocks.id("example:missing").is_none());
        assert!(Registry::parse(b"a:b\na:b\n", ItemId).is_err());
        assert!(Registry::parse(b"missing_namespace", ItemId).is_err());
        Ok(())
    }

    fn reader<'a>(bytes: &'a [u8], items: &'a Registry<ItemId>) -> StackReader<'a> {
        StackReader { bytes, items }
    }

    #[test]
    fn single_stack_requires_one_slot_even_when_empty() -> Result<()> {
        let items = Registry::parse(b"demo:item\n", ItemId)?;
        let empty = [0, 0, 0, 1, 0];
        assert_eq!(reader(&empty, &items).single()?, StackSnapshot::default());
        for bytes in [&[0, 0, 0, 0][..], &[0, 0, 0, 2, 0, 0]] {
            assert!(reader(bytes, &items).inventory().is_ok());
            assert!(reader(bytes, &items).single().is_err());
        }
        assert!(reader(&[0, 0, 0, 1, 0, 0], &items).single().is_err());
        assert!(reader(&[0, 0, 0, 1, 2], &items).single().is_err());
        Ok(())
    }

    #[test]
    fn inventory_validates_both_sides_of_the_eager_limit() -> Result<()> {
        let items = Registry::parse(b"demo:item\n", ItemId)?;
        let limit = StackReader::EAGER_SLOTS;
        for slots in [0, 1, 41, limit - 1, limit, limit + 1, 4096] {
            let mut bytes = Vec::from((slots as i32).to_be_bytes());
            bytes.resize(4 + slots, 0);
            let snapshot = reader(&bytes, &items).inventory()?;
            assert_eq!(snapshot.len(), slots);
            assert!(snapshot.iter().all(StackSnapshot::is_empty));
            bytes.push(0);
            assert!(reader(&bytes, &items).inventory().is_err());
            bytes.pop();
            if slots != 0 {
                for index in [4, 3 + slots] {
                    bytes[index] = 2;
                    assert!(reader(&bytes, &items).inventory().is_err());
                    bytes[index] = 0;
                }
            }
            bytes.pop();
            assert!(reader(&bytes, &items).inventory().is_err());
        }
        Ok(())
    }

    #[test]
    fn bulk_snapshot_preserves_slot_numbers_and_unicode() -> Result<()> {
        let items = Registry::parse(b"minecraft:air\nmod:test\n", ItemId)?;
        let mut bytes = Vec::from(2_i32.to_be_bytes());
        bytes.extend([0, 1]);
        for n in [1_i32, 3, 2, 10] {
            bytes.extend(n.to_be_bytes());
        }
        bytes.push(1);
        let label = "Pick ⛏ 🟨";
        bytes.extend((label.len() as i32).to_be_bytes());
        bytes.extend(label.as_bytes());
        let result = reader(&bytes, &items).inventory()?;
        assert_eq!(result.len(), 2);
        assert!(result[0].is_empty());
        assert_eq!(result[1].name(), label);
        assert_eq!(result[1].item(), items.id("mod:test"));
        assert_eq!(result[1].count(), 3);
        assert_eq!((result[1].damage(), result[1].max_damage()), (2, 10));
        assert!(result[1].is_stackable());
        let mut one = Vec::from(1_i32.to_be_bytes());
        one.extend_from_slice(&bytes[5..]);
        let stack = reader(&one, &items).single()?;
        assert_eq!(stack, result[1]);
        for n in 0..one.len() {
            assert!(reader(&one[..n], &items).single().is_err());
        }
        *one.last_mut().unwrap() = 0xff;
        assert!(reader(&one, &items).single().is_err());
        assert_eq!(stack.name(), label);

        for n in 0..bytes.len() {
            assert!(reader(&bytes[..n], &items).inventory().is_err());
        }
        for i in [4, 5, 22] {
            let mut malformed = bytes.clone();
            malformed[i] = 2;
            assert!(reader(&malformed, &items).inventory().is_err());
        }
        bytes.push(0);
        assert!(reader(&bytes, &items).inventory().is_err());
        Ok(())
    }
}
