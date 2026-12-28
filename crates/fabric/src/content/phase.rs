use super::{Item, ItemKey, RegistrationError, Use};
use std::cell::RefCell;
use std::collections::BTreeSet;

// One immutable per-mod table of function pointers. Never retain an item,
// event view, or object reference. Only items overriding use get a slot.
static USES: std::sync::OnceLock<Vec<Use>> = std::sync::OnceLock::new();

fabric_bindings::if_content_item_use! {
    pub(super) fn handler(slot: i32) -> Option<Use> {
        USES.get()?.get(usize::try_from(slot).ok()?).copied()
    }
}

const LIMIT: usize = 1 << 16;

enum Phase {
    Closed,
    Registering(Batch),
    Ready(Batch),
}

// No JVM references. The common initializer and the immediate Panama
// readback both run under NativeBridge.initialize on the same thread.
thread_local! {
    static PHASE: RefCell<Phase> = const { RefCell::new(Phase::Closed) };
}

struct Batch {
    owner: &'static str,
    names: BTreeSet<Box<str>>,
    bytes: Vec<u8>,
    handlers: Vec<Use>,
}

impl Batch {
    fn check(&self, key: ItemKey<'_>) -> Result<(), RegistrationError> {
        if !key
            .0
            .strip_prefix(self.owner)
            .is_some_and(|v| v.starts_with(':'))
        {
            return Err(RegistrationError::ForeignNamespace);
        }
        if self.names.contains(key.0) {
            return Err(RegistrationError::Duplicate);
        }
        // u16 identifier length, ASCII bytes, u8 stack, i32 uses, u8 flags.
        if key.0.len() > LIMIT.saturating_sub(self.bytes.len() + 8) {
            return Err(RegistrationError::DescriptorFull);
        }
        Ok(())
    }

    fn append(&mut self, key: ItemKey<'_>, item: Item) -> Result<(), RegistrationError> {
        // The factory may itself have registered another item.
        self.check(key)?;
        item.validate()?;
        let tab = item.tab.map(|tab| tab.0.as_bytes());
        let egg = item.egg.map(|mob| mob.as_str().as_bytes());
        let extras = [tab, egg]
            .into_iter()
            .flatten()
            .map(|name| name.len() + 2)
            .sum::<usize>()
            + usize::from(item.food.is_some()) * super::Food::SIZE;
        if extras > LIMIT.saturating_sub(self.bytes.len() + key.0.len() + 8) {
            return Err(RegistrationError::DescriptorFull);
        }
        self.names.insert(key.0.into());
        self.bytes
            .extend_from_slice(&(key.0.len() as u16).to_be_bytes());
        self.bytes.extend_from_slice(key.0.as_bytes());
        // The stack count occupies only seven bits (0 means default, max 99).
        self.bytes
            .push(item.stack.unwrap_or_default() | (u8::from(item.food.is_some()) << 7));
        self.bytes
            .extend_from_slice(&item.durability.unwrap_or_default().to_be_bytes());
        let flags =
            item.rarity.map_or(0, |value| value as u8) | (u8::from(item.fire_resistant) << 3);
        self.bytes.push(
            flags
                | (u8::from(item.use_item.is_some()) << 4)
                | (u8::from(tab.is_some()) << 5)
                | (u8::from(egg.is_some()) << 6)
                | (u8::from(item.block_item) << 7),
        );
        if let Some(food) = item.food {
            food.encode(&mut self.bytes);
        }
        if let Some(handler) = item.use_item {
            self.handlers.push(handler);
        }
        for name in [tab, egg].into_iter().flatten() {
            self.bytes
                .extend_from_slice(&(name.len() as u16).to_be_bytes());
            self.bytes.extend_from_slice(name);
        }
        Ok(())
    }
}

pub(super) fn register(
    key: ItemKey<'_>,
    factory: impl FnOnce() -> Item,
) -> Result<(), RegistrationError> {
    PHASE.with_borrow(|phase| match phase {
        Phase::Registering(batch) => batch.check(key),
        _ => Err(RegistrationError::OutsideInitializer),
    })?;
    let item = factory();
    PHASE.with_borrow_mut(|phase| match phase {
        Phase::Registering(batch) => batch.append(key, item),
        _ => Err(RegistrationError::OutsideInitializer),
    })
}

pub(super) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    if !PHASE.with_borrow(|state| matches!(state, Phase::Closed)) {
        return -2;
    }
    PHASE.set(Phase::Registering(Batch {
        owner,
        names: BTreeSet::new(),
        handlers: Vec::new(),
        bytes: b"RFI1".to_vec(),
    }));
    // fabric_runtime::initialize catches panics and returns a negative status.
    let status = run();
    let Phase::Registering(batch) = PHASE.replace(Phase::Closed) else {
        return -2;
    };
    if status >= 0 {
        PHASE.set(Phase::Ready(batch));
    }
    status
}

pub(super) fn take(out: &mut [u8]) -> i32 {
    PHASE.with_borrow_mut(|phase| {
        let Phase::Ready(batch) = phase else {
            return -1;
        };
        let len = batch.bytes.len();
        let Some(target) = out.get_mut(..len) else {
            return -1;
        };
        if !batch.handlers.is_empty() && USES.set(std::mem::take(&mut batch.handlers)).is_err() {
            *phase = Phase::Closed;
            return -1;
        }
        target.copy_from_slice(&batch.bytes);
        *phase = Phase::Closed;
        len as i32
    })
}
