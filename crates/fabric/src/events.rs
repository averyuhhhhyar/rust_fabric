//! Take a cheap snapshot before dispatch. Only registration while a snapshot
//! is live copies the listener list. Registry locks are released before running user code.
mod chain;
mod decisions;
pub(crate) mod eligibility;
pub mod filter;
pub(crate) mod models;
pub(crate) mod offers;
mod permissions;
mod program;
#[cfg(feature = "async")]
pub(crate) mod session;
mod text;
use eligibility::{Eligible, Registered, publish};
use fabric_bindings::{Arguments, Policy, Stored};
use fabric_runtime::{
    EnvUnowned, JClass, JObject,
    jni::errors::{Error, Result, ThrowRuntimeExAndDefault},
    subscriptions,
};
pub use offers::FluidContainer;
pub use permissions::{
    PermissionKey, PermissionKind, PermissionSubject, PermissionValue, SubjectKind,
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
    sync::{Arc, Mutex, PoisonError, RwLock, TryLockError},
};

type Ordinary = dyn FnMut(&Arguments<'_, '_>) -> Result<u8> + Send;
type ClientLocal = dyn Fn(&Arguments<'_, '_>) -> Result<()>;
type SharedLocal = dyn Fn(&Arguments<'_, '_>) -> Result<()> + Send + Sync;
type Entries<T> = BTreeMap<i32, List<Registered<T>>>;
type Registry<T> = RwLock<Entries<T>>;

/// The common single-listener case has neither a vector nor a worker pool.
/// Snapshotting only bumps one reference count, even with many listeners.
#[derive(Clone, Default)]
pub(crate) enum List<T> {
    #[default]
    Empty,
    One(T),
    Many(Arc<Vec<T>>),
}

impl<T: Clone> List<T> {
    pub(crate) fn push(&mut self, value: T) {
        match self {
            Self::Empty => *self = Self::One(value),
            Self::One(first) => *self = Self::Many(Arc::new(vec![first.clone(), value])),
            Self::Many(items) => Arc::make_mut(items).push(value),
        }
    }

    #[inline]
    pub(crate) fn call(&self, mut invoke: impl FnMut(&T) -> Result<()>) -> Result<()> {
        match self {
            Self::Empty => Ok(()),
            Self::One(handler) => invoke(handler),
            Self::Many(handlers) => handlers.iter().try_for_each(invoke),
        }
    }
}

thread_local! {
    static CLIENT_LOCAL: RefCell<Entries<Rc<ClientLocal>>> = const { RefCell::new(BTreeMap::new()) };
    static DISPATCHING: Cell<bool> = const { Cell::new(false) };
}
static SHARED_LOCAL: Registry<Arc<SharedLocal>> = RwLock::new(BTreeMap::new());
static ORDINARY: Registry<Arc<Mutex<Ordinary>>> = RwLock::new(BTreeMap::new());

fn add<T: Clone>(registry: &Registry<T>, key: Key, listener: T) {
    publish(key, listener, |registered| {
        registry
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(key.id)
            .or_default()
            .push(registered);
    });
}

fn listeners<T: Clone>(registry: &Registry<T>, event: i32) -> List<Registered<T>> {
    registry
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&event)
        .cloned()
        .unwrap_or_default()
}

struct DispatchGuard {
    nested: bool,
}

impl DispatchGuard {
    fn enter() -> Self {
        Self {
            nested: DISPATCHING.replace(true),
        }
    }
}

impl Drop for DispatchGuard {
    fn drop(&mut self) {
        DISPATCHING.set(self.nested);
    }
}

/// A shared event can arrive on both the client and integrated server at once.
/// Serialize access to each FnMut. A synchronous reentry from Java must never
/// wait on a callback already serving the outer event.
fn lock_listener<T: ?Sized>(
    listener: &Mutex<T>,
    nested: bool,
) -> Result<std::sync::MutexGuard<'_, T>> {
    Ok(if nested {
        match listener.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(Error::TryLock),
        }
    } else {
        listener.lock().unwrap_or_else(PoisonError::into_inner)
    })
}

fn invoke(listener: &Mutex<Ordinary>, args: &Arguments<'_, '_>, nested: bool) -> Result<u8> {
    lock_listener(listener, nested)?(args)
}

#[derive(Clone, Copy)]
pub(crate) struct Key {
    id: i32,
    label: &'static str,
    group: i32,
}
impl Key {
    const fn new(id: i32, label: &'static str) -> Self {
        let ids = fabric_bindings::ENABLED;
        let mut index = 0;
        while index < ids.len() {
            if ids[index] == id {
                return Self {
                    id,
                    label: "",
                    group: 0,
                };
            }
            index += 1;
        }
        Self {
            id,
            label,
            group: 0,
        }
    }

    #[inline]
    fn track(self) {
        if !self.label.is_empty() {
            let _: Result<()> = fabric_bindings::omitted(self.label);
        }
    }
    fn register(self, handler: impl FnMut(&Arguments<'_, '_>) -> Result<u8> + Send + 'static) {
        add(&ORDINARY, self, Arc::new(Mutex::new(handler)));
    }
}

fn client_local(key: Key, handler: impl Fn(&Arguments<'_, '_>) -> Result<()> + 'static) {
    client_local_at(key, |_| (Rc::new(handler), ()));
}

// Build framework state for the exact append-only slot while registering.
// Do not invoke user code or subscribe to another event from this closure.
fn client_local_at<R>(key: Key, create: impl FnOnce(usize) -> (Rc<ClientLocal>, R)) -> R {
    publish(key, (), |Registered { slot, .. }| {
        let (callback, result) = create(slot);
        CLIENT_LOCAL.with_borrow_mut(|map| {
            map.entry(key.id)
                .or_default()
                .push(Registered { slot, callback })
        });
        result
    })
}

fn shared_local(
    key: Key,
    handler: impl Fn(&Arguments<'_, '_>) -> Result<()> + Send + Sync + 'static,
) {
    add(&SHARED_LOCAL, key, Arc::new(handler));
}

/// The standard interaction outcomes for Fabric item, block and entity callbacks.
/// Pass continues to the next listener. ItemEvents and BlockEvents use None to continue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum InteractionResult {
    Pass = 1,
    Success,
    SuccessServer,
    Consume,
    Fail,
    TryWithEmptyHand,
}

/// Fabric's three-way permission result. Only `Pass` asks the next listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum EventResult {
    Pass,
    Allow,
    Deny,
}

/// Built-in Minecraft reasons for rejecting a sleep attempt.
/// Return `None` to keep checking. Custom messages are not supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum BedSleepingProblem {
    TooFarAway = 1,
    Obstructed,
    OtherProblem,
    NotSafe,
}

/// Fabric's three-way answer. Only `Default` defers to the next listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum TriState {
    Default,
    True,
    False,
}

trait Reply {
    fn code(self) -> u8;
}
impl Reply for () {
    fn code(self) -> u8 {
        0
    }
}
impl Reply for TriState {
    fn code(self) -> u8 {
        self as u8
    }
}
impl Reply for bool {
    fn code(self) -> u8 {
        u8::from(self)
    }
}
impl Reply for InteractionResult {
    fn code(self) -> u8 {
        self as u8
    }
}
impl Reply for Option<InteractionResult> {
    fn code(self) -> u8 {
        self.map_or(0, Reply::code)
    }
}

impl Reply for EventResult {
    fn code(self) -> u8 {
        self as u8
    }
}
impl Reply for Option<BedSleepingProblem> {
    fn code(self) -> u8 {
        self.map_or(0, |value| value as u8)
    }
}
impl Reply for Option<fabric_bindings::Direction> {
    fn code(self) -> u8 {
        match self {
            None => 0,
            Some(fabric_bindings::Direction::Unknown(_)) => u8::MAX,
            Some(direction) => (direction.ordinal() + 1) as u8,
        }
    }
}

// Decisions normally fit in the low byte of the registration revision.
// Replacement callbacks also return an object reference. Publish it into this
// invocation's typed Java array while the originating frame is still live.
trait Complete {
    fn complete(self, args: &Arguments<'_, '_>) -> Result<u8>;
}
impl<T: Reply> Complete for T {
    fn complete(self, _: &Arguments<'_, '_>) -> Result<u8> {
        Ok(self.code())
    }
}
macro_rules! complete_object {
    ($($name:ident),*) => {$(
        impl Complete for Option<fabric_bindings::$name<'_, '_>> {
            fn complete(self, args: &Arguments<'_, '_>) -> Result<u8> {
                let Some(value) = self else { return Ok(0) };
                let Stored::ObjectResult(array) = &args.slots[5] else {
                    return Err(Error::WrongObjectType);
                };
                value.with_java(|java, raw| array.set_element(java.env, 0, raw))?;
                Ok(1)
            }
        }
    )*}
}
complete_object!(ItemStack, Advancement, LootTable);

impl Complete for Option<crate::client::Tooltip<'_, '_>> {
    fn complete(self, args: &Arguments<'_, '_>) -> Result<u8> {
        let Some(value) = self else { return Ok(0) };
        let (Stored::TooltipComponent(input), Stored::ObjectResult(output)) =
            (&args.slots[0], &args.slots[5])
        else {
            return Err(Error::WrongObjectType);
        };
        match value {
            crate::client::Tooltip::Text(label) => input.with_java(|java, _| {
                let text = fabric_runtime::jni::objects::Auto::new(java.env.new_string(label)?);
                output.set_element(java.env, 0, &*text)?;
                Ok(1)
            }),
            crate::client::Tooltip::Custom(view) => view.with_java(|java, raw| {
                output.set_element(java.env, 0, raw)?;
                Ok(2)
            }),
        }
    }
}

fn neutral(policy: Policy) -> u8 {
    match policy {
        Policy::StopOnFalse | Policy::AllTrue => 1,
        Policy::FirstNonPass => InteractionResult::Pass.code(),
        Policy::FirstEventResult => EventResult::Pass.code(),
        Policy::FirstTriState => TriState::Default.code(),
        Policy::Ordered | Policy::Consume => 0,
        Policy::StopOnTrue | Policy::FirstNonNull | Policy::FirstSleepingProblem => 0,
        Policy::ChainDirection | Policy::ChainComponent | Policy::ChainPosition => {
            unreachable!("a chain starts with its input value")
        }
        Policy::Notify => unreachable!("notifications have no result"),
    }
}

fn decide<T: Clone>(
    callbacks: &List<T>,
    policy: Policy,
    mut vote: impl FnMut(&T) -> Result<u8>,
) -> Result<u8> {
    let initial = neutral(policy);
    let items = match callbacks {
        List::Empty => return Ok(initial),
        List::One(f) => return vote(f),
        List::Many(group) => group,
    };
    let mut result = initial;
    for f in items.iter() {
        if policy == Policy::AllTrue {
            result &= vote(f)?;
        } else {
            result = vote(f)?;
            if result != initial {
                break;
            }
        }
    }
    Ok(result)
}

// The final Fabric result counts only our own votes. The incoming flag
// still propagates to every callback, even if none of them vote to consume.
fn consume<T: Clone>(
    callbacks: &List<T>,
    mut args: Arguments<'_, '_>,
    mut vote: impl FnMut(&T, &Arguments<'_, '_>) -> Result<u8>,
) -> Result<u8> {
    let mut consumed = 0;
    callbacks.call(|f| {
        if vote(f, &args)? != 0 {
            args.slots[5] = Stored::Consumed;
            consumed = 1;
        }
        Ok(())
    })?;
    Ok(consumed)
}

// CHAIN passes even a null result to the next callback. Keep the changing
// scalar inside this invocation, independent of nested events or new listeners.
fn chain_direction<T: Clone>(
    callbacks: &List<T>,
    mut args: Arguments<'_, '_>,
    mut apply: impl FnMut(&T, &Arguments<'_, '_>) -> Result<u8>,
) -> Result<u8> {
    if !(-1..=5).contains(&args.scalars[0]) {
        return Err(Error::WrongObjectType);
    }
    callbacks.call(|listener| {
        let code = apply(listener, &args)?;
        if code > 6 {
            return Err(Error::WrongObjectType);
        }
        args.scalars[0] = i64::from(code) - 1;
        Ok(())
    })?;
    Ok((args.scalars[0] + 1) as u8)
}

fn run(
    event: i32,
    args: Arguments<'_, '_>,
    client: bool,
    policy: Policy,
    mask: &Eligible,
) -> Result<u8> {
    let guard = DispatchGuard::enter();
    if fabric_bindings::OBJECT_CHAINS
        && matches!(policy, Policy::ChainPosition | Policy::ChainComponent)
    {
        return chain::dispatch(event, args, policy, guard.nested);
    }
    let callbacks = listeners(&ORDINARY, event);
    let active = |slot| fabric_bindings::FILTERS.is_empty() || mask.contains(slot);
    if policy != Policy::Notify {
        if policy == Policy::Consume {
            return consume(&callbacks, args, |f, current| {
                invoke(&f.callback, current, guard.nested)
            });
        }
        if policy == Policy::ChainDirection {
            return chain_direction(&callbacks, args, |f, current| {
                invoke(&f.callback, current, guard.nested)
            });
        }
        return decide(&callbacks, policy, |f| {
            if active(f.slot) {
                invoke(&f.callback, &args, guard.nested)
            } else {
                Ok(neutral(policy))
            }
        });
    }
    let unconfined = fabric_bindings::unconfined_delivery(event);
    if client && !unconfined {
        let local = CLIENT_LOCAL.with_borrow(|map| map.get(&event).cloned().unwrap_or_default());
        local.call(|f| {
            if active(f.slot) {
                (f.callback)(&args)
            } else {
                Ok(())
            }
        })?;
    } else {
        listeners(&SHARED_LOCAL, event).call(|f| {
            if active(f.slot) {
                (f.callback)(&args)
            } else {
                Ok(())
            }
        })?;
    }
    // A sparse match can turn a large fan-out into a direct callback. Check
    // before acquiring the pool or creating a scoped game-thread reader.
    if fabric_bindings::event_mask(event).is_some()
        && let List::Many(group) = &callbacks
    {
        let mut selected = group.iter().filter(|f| active(f.slot));
        let Some(first) = selected.next() else {
            return Ok(0);
        };
        if selected.next().is_none() {
            return invoke(&first.callback, &args, guard.nested);
        }
    }
    #[cfg(feature = "parallel")]
    // Do not run the scoped game-thread service loop on network or resource workers.
    if !unconfined
        && !guard.nested
        && let List::Many(group) = &callbacks
        && let Some(pool) = crate::parallel::workers()
    {
        use rayon::prelude::*;
        fabric_bindings::threaded::drive(args, pool, |reader| {
            group
                .par_iter()
                .filter(|f| active(f.slot))
                .try_for_each(|f| invoke(&f.callback, &reader.arguments(), false).map(|_| ()))
        })?;
        return Ok(0);
    }
    callbacks.call(|f| {
        if active(f.slot) {
            invoke(&f.callback, &args, guard.nested)?;
        }
        Ok(())
    })?;
    Ok(0)
}

// Dispatch inspects lifecycle IDs even when no callback was registered.
// Extract scalars at compile time. Materializing a Key in unoptimized code
// retains its discovery marker and falsely selects the event.
const COMMAND_REGISTRATION_ID: i32 = server::CommandRegistrationCallback::EVENT.0.id;
const COMMAND_CATALOG: bool = fabric_bindings::COMMANDS
    && server::CommandRegistrationCallback::EVENT
        .0
        .label
        .is_empty();
const CLIENT_JOIN_ID: i32 = client::ClientPlayConnectionEvents::JOIN.0.id;
const CLIENT_DISCONNECT_ID: i32 = client::ClientPlayConnectionEvents::DISCONNECT.0.id;
const CLIENT_STOPPING_ID: i32 = client::ClientLifecycleEvents::CLIENT_STOPPING.0.id;
const JOIN_TOKEN_ONLY: bool = !client::ClientPlayConnectionEvents::JOIN.0.label.is_empty();

// Resource preparation always disables live access. Network callbacks do so
// when Java reports a different thread. Validate before touching session state.
fn delivery(wire_id: i32, session: Option<i64>) -> Result<(i32, bool)> {
    let event = wire_id & i32::MAX;
    let off_owner = wire_id < 0;
    if event > i32::from(u8::MAX)
        || (off_owner && !fabric_bindings::unconfined_delivery(event))
        || (!off_owner
            && (fabric_bindings::resource_preparation(event)
                || fabric_bindings::model_modifier(event)))
    {
        return Err(Error::WrongObjectType);
    }
    if let Some(token) = session
        && token != 0
    {
        // Positive tokens come from client ticks and JOIN. A retirement is
        // valid only on the two matching client lifecycle endpoints.
        let valid_origin = if token > 0 {
            event == client::ClientTickEvents::START_CLIENT_TICK.event_id()
                || event == client::ClientTickEvents::END_CLIENT_TICK.event_id()
                || event == CLIENT_JOIN_ID
        } else {
            event == CLIENT_DISCONNECT_ID || event == CLIENT_STOPPING_ID
        };
        let id = token.unsigned_abs();
        if !valid_origin
            || !(1..=i32::MAX as u64).contains(&(id >> 32))
            || id as u32 > i32::MAX as u32
        {
            return Err(Error::WrongObjectType);
        }
    }
    Ok((event, off_owner))
}

/// One native transition per Fabric event, including the return decision.
/// Primitive values cross as bits. Only callbacks that return objects need
/// private result storage.
pub fn dispatch<'local>(
    mut unowned: EnvUnowned<'local>,
    class: JClass<'local>,
    event: i32,
    mut inputs: [JObject<'local>; 6],
    scalars: [i64; 4],
    session: Option<i64>,
) -> i32 {
    unowned
        .with_env(|env| -> Result<i32> {
            let (event, off_owner) = delivery(event, session)?;
            #[cfg(feature = "async")]
            let _owner = session.map(session::Guard::enter);
            // No Rust callback or PacketSender was selected for this JOIN.
            // Observing the token already retired the previous generation.
            if JOIN_TOKEN_ONLY && session.is_some() && event == CLIENT_JOIN_ID {
                return Ok(subscriptions() << 8);
            }
            #[cfg(feature = "async")]
            session::stop(event);
            if let Some(offline) = fabric_bindings::permission_kind(event) {
                let result = permissions::dispatch(env, event, offline, inputs, scalars)?;
                return Ok((subscriptions() << 8) | i32::from(result));
            }
            if fabric_bindings::model_modifier(event) {
                let result = models::dispatch(env, event, inputs)?;
                return Ok((subscriptions() << 8) | i32::from(result));
            }
            if Some(event) == fabric_bindings::FLUID_PROVIDER
                || Some(event) == fabric_bindings::ITEM_FLUID_PROVIDER
            {
                let result = offers::dispatch(env, event, inputs, scalars)?;
                return Ok((subscriptions() << 8) | i32::from(result));
            }
            if fabric_bindings::text_chain(event) {
                let [holder, ..] = inputs;
                let changed = text::dispatch(env, event, holder)?;
                return Ok((subscriptions() << 8) | i32::from(changed));
            }
            let mask = Eligible::capture(env, event, &mut inputs, &scalars)?;
            // A combined observer and catalog have one Java callback. Extract
            // the private return object before decoding the two user views.
            let catalog = if COMMAND_CATALOG && event == COMMAND_REGISTRATION_ID {
                if inputs[2].is_null() {
                    return Err(Error::WrongObjectType);
                }
                Some(std::mem::replace(&mut inputs[2], JObject::null()))
            } else {
                None
            };
            let result = {
                let frame = fabric_bindings::Context::new(env, class, off_owner);
                let (args, client, policy) = Arguments::decode(&frame, event, inputs, scalars)?;
                run(event, args, client, policy, &mask)?
            };
            if let Some(catalog) = catalog {
                // Include commands registered by these listeners in this
                // dispatcher. No registry lock is held while listeners run.
                crate::server::commands::describe(env, &catalog)?;
            }
            Ok((subscriptions() << 8) | i32::from(result))
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

macro_rules! object_arg {
    ($args:ident,$index:expr,$ty:ident) => {
        match &$args.slots[$index] {
            Stored::$ty(value) => value,
            _ => return Err(Error::WrongObjectType),
        }
    };
}
macro_rules! optional_arg {
    ($args:ident,$index:expr,$ty:ident) => {
        match &$args.slots[$index] {
            Stored::$ty(value) => Some(value),
            Stored::Empty => None,
            _ => return Err(Error::WrongObjectType),
        }
    };
}
macro_rules! text_arg {
    ($args:ident,$index:expr) => {
        match &$args.slots[$index] {
            Stored::Text(value) => value.as_ref(),
            _ => return Err(Error::WrongObjectType),
        }
    };
}
macro_rules! local {
    (client,$key:expr,$handler:expr) => {
        client_local($key, $handler)
    };
    (shared,$key:expr,$handler:expr) => {
        shared_local($key, $handler)
    };
}

macro_rules! event_api {
    (
        $name:ident, chain [$reply:ty], $args:ident, [$frame:lifetime, $local:lifetime],
        $($arg:ident: [$ty:ty] => $value:expr),* $(,)?
    ) => {
        /// A synchronous modifier. Each callback sees the preceding result.
        #[derive(Clone, Copy)]
        pub struct $name(pub(crate) Key);

        impl $name {
            /// Edit the current value in registration order.
            pub fn register(
                self,
                mut listener: impl for<$frame, $local> FnMut($($ty),*) -> Result<$reply> + Send + 'static,
            ) {
                chain::register(self.0, move |$args| {
                    let next = listener($($value),*)?;
                    chain::Apply::apply(next, $args)
                });
            }

            /// Modifiers always run on the invoking Java thread.
            pub fn register_local(
                self,
                listener: impl for<$frame, $local> FnMut($($ty),*) -> Result<$reply> + Send + 'static,
            ) {
                self.register(listener);
            }
        }
    };
    (
        $name:ident, [$reply:ty], $kind:ident, [$($bound:ident),*], $stop:expr,
        $args:ident, [$frame:lifetime, $local:lifetime],
        $($arg:ident: [$ty:ty] => $value:expr),* $(,)?
    ) => {
        /// A synchronous decision. The event determines the continuation rule.
        #[derive(Clone, Copy)]
        pub struct $name(pub(crate) Key);

        impl $name {
            /// Preserve Fabric registration order and the event's short-circuit policy.
            pub fn register(
                self,
                mut listener: impl for<$frame, $local> FnMut($($ty),*) -> Result<$reply> + Send + 'static,
            ) {
                self.0.register(move |$args| listener($($value),*)?.complete($args));
            }

            /// Decision listeners always run on the invoking Java thread.
            pub fn register_local(
                self,
                listener: impl for<$frame, $local> FnMut($($ty),*) -> Result<$reply> + Send + 'static,
            ) {
                self.register(listener);
            }
        }
    };
    (
        $name:ident, notification, $kind:ident, [$($bound:ident),*], $stop:expr,
        $args:ident, [$frame:lifetime, $local:lifetime],
        $($arg:ident: [$ty:ty] => $value:expr),* $(,)?
    ) => {
        #[derive(Clone, Copy)]
        pub struct $name(pub(crate) Key);

        impl $name {
            /// Run a lone listener directly. Multiple listeners can run on Rayon
            /// with live reads and mutations serviced by the owning game thread.
            pub fn register(
                self,
                mut listener: impl for<$frame, $local> FnMut($($ty),*) -> Result<()> + Send + 'static,
            ) {
                self.0.register(move |$args| listener($($value),*).map(|()| 0));
            }

            /// Execute in order on the invoking thread before ordinary callbacks.
            pub fn register_local(
                self,
                listener: impl for<$frame, $local> Fn($($ty),*) -> Result<()> + 'static $(+ $bound)*,
            ) {
                local!($kind, self.0, move |$args| listener($($value),*));
            }

            #[cfg(feature = "parallel")]
            /// Capture one snapshot on the owning thread and share it among workers.
            pub fn parallel<S: Send + Sync + 'static>(
                self,
                snapshot: impl for<$frame, $local> Fn($($ty),*) -> Result<Option<S>> + 'static $(+ $bound)*,
            ) -> Arc<crate::parallel::ParallelListeners<S>> {
                self.parallel_collect(snapshot, |$($arg,)* _| {
                    let _ = ($($arg,)*);
                    Ok(())
                })
            }

            #[cfg(feature = "parallel")]
            /// Apply the ordered worker results on the owning thread.
            pub fn parallel_collect<S: Send + Sync + 'static, O: Send + 'static>(
                self,
                snapshot: impl for<$frame, $local> Fn($($ty),*) -> Result<Option<S>> + 'static $(+ $bound)*,
                apply: impl for<$frame, $local> Fn($($ty,)* &[O]) -> Result<()> + 'static $(+ $bound)*,
            ) -> Arc<crate::parallel::ParallelListeners<S, O>> {
                let listeners = Arc::new(crate::parallel::ParallelListeners::new());
                let group = Arc::clone(&listeners);
                self.register_local(move |$($arg),*| {
                    group.dispatch(|| snapshot($($arg),*), |out| apply($($arg,)* out))
                });
                listeners
            }

            #[cfg(feature = "async")]
            /// Start an owned Tokio future. Pending work skips additional invocations.
            pub fn register_async<Fut: Future<Output = ()> + Send + 'static>(
                self,
                work: impl Fn() -> Fut + Send + Sync + 'static,
            ) -> std::io::Result<()> {
                self.register_async_with(
                    |$($arg),*| {
                        let _ = ($($arg,)*);
                        Ok(Some(()))
                    },
                    move |()| work(),
                )
            }

            #[cfg(feature = "async")]
            /// Capture owned input on the event thread before spawning the future.
            pub fn register_async_with<I: Send + 'static, Fut: Future<Output = ()> + Send + 'static>(
                self,
                snapshot: impl for<$frame, $local> Fn($($ty),*) -> Result<Option<I>> + 'static $(+ $bound)*,
                work: impl Fn(I) -> Fut + Send + Sync + 'static,
            ) -> std::io::Result<()> {
                let task = crate::asynchronous::Task::new(work)?;
                if self.0.id != $stop.0.id {
                    let cancel = Arc::clone(&task);
                    $stop.register_local(move |_| {
                        cancel.cancel();
                        Ok(())
                    });
                }
                self.register_local(move |$($arg),*| task.run(|| snapshot($($arg),*)));
                Ok(())
            }
        }
    };
}

mod action;
pub use action::{Action, HeldItems};
mod snapshot;
pub use snapshot::{Snapshot, SnapshotTick};
mod tick;
#[cfg(any(feature = "parallel", feature = "async"))]
pub use tick::ReadyTick;
pub use tick::{Captured, Guarded, Tick};

include!("../../fabric-bindings/src/event_api.rs");

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn empty_args() -> Arguments<'static, 'static> {
        Arguments {
            slots: std::array::from_fn(|_| Stored::Empty),
            scalars: [0; 4],
            samples: Default::default(),
        }
    }

    #[test]
    fn model_worker_cannot_reclassify_as_owner() {
        let key = client::BuiltInBlockModelsCallback::EVENT.0;
        if fabric_bindings::resource_preparation(key.id) {
            assert!(delivery(key.id, None).is_err());
            assert_eq!(delivery(key.id | i32::MIN, None).unwrap(), (key.id, true));
            assert!(delivery(key.id | i32::MIN, Some(1)).is_err());
        }
        assert_eq!(
            client::LevelRenderEvents::END_EXTRACTION.0.id,
            client::LevelExtractionEvents::END_EXTRACTION.0.id
        );
        assert_eq!(
            client::LevelRenderEvents::AFTER_BLOCK_OUTLINE_EXTRACTION
                .0
                .id,
            client::LevelExtractionEvents::AFTER_BLOCK_OUTLINE_EXTRACTION
                .0
                .id
        );
    }
    #[test]
    fn network_delivery_uses_the_shared_registry_even_on_the_client() {
        for key in [
            client::ClientPlayConnectionEvents::DISCONNECT.0,
            client::ClientConfigurationConnectionEvents::DISCONNECT.0,
            client::ClientConfigurationConnectionEvents::INIT.0,
            client::ClientConfigurationConnectionEvents::START.0,
            client::ClientConfigurationConnectionEvents::READY.0,
            client::ServerboundConfigurationChannelEvents::REGISTER.0,
            client::ServerboundConfigurationChannelEvents::UNREGISTER.0,
            client::ServerboundPlayChannelEvents::REGISTER.0,
            client::ServerboundPlayChannelEvents::UNREGISTER.0,
            server::ClientboundConfigurationChannelEvents::REGISTER.0,
            server::ClientboundConfigurationChannelEvents::UNREGISTER.0,
            server::ClientboundPlayChannelEvents::REGISTER.0,
            server::ClientboundPlayChannelEvents::UNREGISTER.0,
            client::ClientLoginConnectionEvents::INIT.0,
            client::ClientLoginConnectionEvents::QUERY_START.0,
            client::ClientLoginConnectionEvents::DISCONNECT.0,
            server::ServerLoginConnectionEvents::INIT.0,
            server::ServerLoginConnectionEvents::QUERY_START.0,
            server::ServerLoginConnectionEvents::DISCONNECT.0,
            server::ServerConfigurationConnectionEvents::BEFORE_CONFIGURE.0,
            server::ServerConfigurationConnectionEvents::CONFIGURE.0,
            server::ServerPlayConnectionEvents::DISCONNECT.0,
            server::ServerConfigurationConnectionEvents::DISCONNECT.0,
        ] {
            assert!(fabric_bindings::unconfined_delivery(key.id));
            assert_eq!(delivery(key.id, None).unwrap(), (key.id, false));
            assert_eq!(
                delivery(key.id | i32::MIN, Some(0)).unwrap(),
                (key.id, true)
            );
        }
        let disconnect = client::ClientPlayConnectionEvents::DISCONNECT.0.id | i32::MIN;
        let start = client::ClientConfigurationConnectionEvents::START.0.id | i32::MIN;
        let tick = client::ClientTickEvents::END_CLIENT_TICK.event_id();
        let token = 1_i64 << 32;
        assert!(delivery(tick, Some(token)).is_ok());
        let join = client::ClientPlayConnectionEvents::JOIN.0.id;
        assert!(delivery(join, Some(token)).is_ok());
        assert!(delivery(join, Some(-token)).is_err());
        assert!(delivery(join | i32::MIN, Some(token)).is_err());
        assert!(delivery(disconnect, Some(-token)).is_ok());
        assert!(delivery(disconnect, Some(token)).is_err());
        assert!(delivery(start, Some(-token)).is_err());
        assert!(delivery(tick, Some(-token)).is_err());
        for invalid in [i64::MIN, -1, -(token + i64::from(u32::MAX))] {
            assert!(delivery(disconnect, Some(invalid)).is_err());
        }
        let init = client::ClientPlayConnectionEvents::INIT.0.id;
        assert!(!fabric_bindings::unconfined_delivery(init));
        for invalid in [
            init | i32::MIN,
            i32::MIN,
            -1,
            -2,
            1 << 30,
            (1 << 30) | i32::MIN,
        ] {
            assert!(delivery(invalid, None).is_err());
        }
    }

    #[test]
    fn shared_callbacks_serialize_cross_thread_calls_and_reject_recursive_borrows() {
        let mut calls = 0;
        let handler: Arc<Mutex<Ordinary>> = Arc::new(Mutex::new(move |_: &Arguments<'_, '_>| {
            calls += 1;
            std::thread::yield_now();
            Ok(calls)
        }));
        let lock = handler.lock().unwrap();
        assert!(matches!(
            invoke(&handler, &empty_args(), true),
            Err(Error::TryLock)
        ));
        drop(lock);
        let results = std::thread::scope(|scope| {
            let fire = || (0..100).map(|_| invoke(&handler, &empty_args(), false).unwrap());
            let other = scope.spawn(move || fire().collect::<Vec<_>>());
            let mut values: Vec<_> = fire().collect();
            values.extend(other.join().unwrap());
            values.sort_unstable();
            values
        });
        assert_eq!(results, (1..=200).collect::<Vec<_>>());
    }

    #[test]
    fn fabric_decisions_preserve_order_and_termination() -> Result<()> {
        for (policy, values, expected, count) in [
            (Policy::FirstEventResult, [0, 2, 1], 2, 2),
            (Policy::FirstTriState, [0, 1, 2], 1, 2),
            (Policy::Ordered, [0, 0, 0], 0, 3),
            (Policy::FirstSleepingProblem, [0, 3, 2], 3, 2),
            (Policy::AllTrue, [1, 0, 1], 0, 3),
            (Policy::StopOnFalse, [1, 0, 1], 0, 2),
            (Policy::StopOnTrue, [0, 1, 0], 1, 2),
            (Policy::FirstNonNull, [0, 1, 4], 1, 2),
            (Policy::FirstNonPass, [1, 1, 4], 4, 3),
        ] {
            let callbacks = List::Many(Arc::new(values.to_vec()));
            let mut calls = 0;
            let result = decide(&callbacks, policy, |value| {
                calls += 1;
                Ok(*value)
            })?;
            assert_eq!((result, calls), (expected, count), "{policy:?}");
        }
        Ok(())
    }

    #[test]
    fn mouse_consumption_forwards_prior_votes_without_skipping_or_leaking() -> Result<()> {
        let mut seen = vec![];
        let listeners = List::Many(Arc::new(vec![0, 1, 0]));
        let result = consume(&listeners, empty_args(), |vote, args| {
            seen.push(matches!(args.slots[5], Stored::Consumed));
            assert_eq!(
                consume(&List::One(()), empty_args(), |_, nested| {
                    assert!(!matches!(nested.slots[5], Stored::Consumed));
                    Ok(1)
                })?,
                1
            );
            Ok(*vote)
        })?;
        assert_eq!(seen, [false, false, true]);
        assert_eq!(result, 1);
        let mut initial = empty_args();
        initial.slots[5] = Stored::Consumed;
        assert_eq!(
            consume(&List::One(()), initial, |_, args| {
                assert!(matches!(args.slots[5], Stored::Consumed));
                Ok(0)
            })?,
            0
        );
        Ok(())
    }

    #[test]
    fn directions_chain_null_and_nested_replacements_without_aliasing() -> Result<()> {
        use fabric_bindings::Direction::{East, Unknown, West};
        let mut args = empty_args();
        args.scalars[0] = -1;
        assert_eq!(
            chain_direction::<()>(&List::Empty, args, |_, _| unreachable!())?,
            0
        );
        let mut seen = Vec::new();
        let callbacks = List::Many(Arc::new(vec![None, Some(East), Some(West)]));
        let result = chain_direction(&callbacks, empty_args(), |reply, args| {
            seen.push(args.scalars[0]);
            let nested =
                chain_direction(&List::One(()), empty_args(), |_, _| Ok(Some(West).code()))?;
            assert_eq!(nested, Some(West).code());
            Ok(reply.code())
        })?;
        assert_eq!(seen, [0, -1, i64::from(East.ordinal())]);
        assert_eq!(result, Some(West).code());
        for invalid in [-2, 6, i64::MAX] {
            let mut args = empty_args();
            args.scalars[0] = invalid;
            assert!(chain_direction(&List::One(()), args, |_, _| unreachable!()).is_err());
        }
        assert!(
            chain_direction(&List::One(()), empty_args(), |_, _| Ok(
                Some(Unknown(0)).code()
            ))
            .is_err()
        );
        Ok(())
    }
}
