//! Client key mappings, registered exactly once during client initialization.
//!
//! ```no_run
//! use fabric::client::{event::ClientTickEvents, keys::{Binding, Category, Input}};
//! use fabric::prelude::*;
//!
//! #[fabric::init(id = "beacon")]
//! pub struct Beacon;
//! impl ClientModInitializer for Beacon {
//!     fn on_initialize_client() {
//!         let key = Binding::new(Input::Letter('b')).category(Category::Gameplay)
//!             .register("beacon:toggle").unwrap();
//!         ClientTickEvents::END_CLIENT_TICK.register_local(move |client| {
//!             while key.consume_click(client)? { println!("toggle"); }
//!             Ok(())
//!         });
//!     }
//! }
//! ```
//!
//! Supply `key.beacon.toggle` in `resources/assets/beacon/lang/en_us.json`.
//! Minecraft owns physical mappings, user rebindings and click counts.
//! Each query needs a live client on its owning thread. No polling listener is
//! installed by the framework, and no key state is cached across events.

use crate::minecraft::client::Minecraft;
use jni::{JValue, jni_sig, jni_str};
use std::{cell::RefCell, collections::BTreeSet, fmt};

/// Default input, resolved by Minecraft's own named key table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Input {
    Unbound,
    /// A single ASCII letter, case insensitive.
    Letter(char),
    /// A digit from 0 through 9.
    Digit(u8),
    /// F1 through F24.
    Function(u8),
    /// Button numbers 1 (left), 2 (middle), 3 (right), and 4–8.
    Mouse(u8),
    Space,
    Enter,
    Tab,
}
impl Input {
    fn name(self) -> Result<String, RegistrationError> {
        Ok(match self {
            Self::Letter(c) if c.is_ascii_alphabetic() => {
                format!("key.keyboard.{}", c.to_ascii_lowercase())
            }
            Self::Digit(i @ 0..=9) => format!("key.keyboard.{i}"),
            Self::Function(i @ 1..=24) => format!("key.keyboard.f{i}"),
            Self::Mouse(1) => "key.mouse.left".into(),
            Self::Mouse(2) => "key.mouse.middle".into(),
            Self::Mouse(3) => "key.mouse.right".into(),
            Self::Mouse(i @ 4..=8) => format!("key.mouse.{i}"),
            Self::Unbound => "key.keyboard.unknown".into(),
            Self::Space => "key.keyboard.space".into(),
            Self::Enter => "key.keyboard.enter".into(),
            Self::Tab => "key.keyboard.tab".into(),
            _ => return Err(RegistrationError::InvalidInput),
        })
    }
}

/// Select a controls section. Defaults to Miscellaneous.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Category {
    /// One shared section for this mod, translated with `key.category.<mod>.controls`.
    Mod,
    Gameplay,
    Movement,
    Inventory,
    Multiplayer,
    Misc,
}

/// Fabric decides which contexts are active and which overlap.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Context {
    InGame,
    InScreen,
    All,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegistrationError {
    OutsideInitializer,
    InvalidName,
    ForeignNamespace,
    InvalidInput,
    Duplicate,
    DescriptorFull,
}
impl fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OutsideInitializer=>"register keys during client initialization",
            Self::InvalidName=>"expected mod_id:action with 1–255 lowercase ASCII letters, digits, hyphens or underscores in the action",
            Self::ForeignNamespace=>"key namespace must match this mod's ID",
            Self::InvalidInput=>"key outside supported range",
            Self::Duplicate=>"duplicate key name",
            Self::DescriptorFull=>"key mappings exceed the 64 KiB limit",
        })
    }
}
impl std::error::Error for RegistrationError {}

/// A declaration for a user-rebindable control.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Binding {
    input: Input,
    category: Category,
    context: Context,
}

impl Binding {
    pub const fn new(input: Input) -> Self {
        Self {
            input,
            category: Category::Misc,
            context: Context::InGame,
        }
    }
    pub const fn category(mut self, category: Category) -> Self {
        self.category = category;
        self
    }
    pub const fn context(mut self, context: Context) -> Self {
        self.context = context;
        self
    }
    /// Register one action under a unique `mod_id:action`. Two actions may
    /// share an input, including in overlapping contexts. Use
    /// [Mapping::conflicts_with] to detect conflicts after user rebinding.
    pub fn register(self, id: &str) -> Result<Mapping, RegistrationError> {
        if !fabric_bindings::CLIENT_KEYS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[client.keys]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        register(self, id)
    }
}

/// A mod-local slot, never a JVM reference.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Mapping(i32);

impl Mapping {
    fn query(self, client: &Minecraft<'_, '_>, op: i32, other: i32) -> crate::Result<bool> {
        client.with_java(|java, raw| {
            java.env
                .call_static_method(
                    java.bridge,
                    jni_str!("queryKey"),
                    jni_sig!("(Ljava/lang/Object;III)Z"),
                    &[
                        JValue::Object(raw.as_ref()),
                        JValue::Int(self.0),
                        JValue::Int(op),
                        JValue::Int(other),
                    ],
                )?
                .z()
        })
    }
    /// Consume one queued click, including repeated presses within the same tick.
    pub fn consume_click(self, client: &Minecraft<'_, '_>) -> crate::Result<bool> {
        if !fabric_bindings::CLIENT_KEY_CLICK {
            return fabric_bindings::omitted("__rustfabric_use_v2[client.keys.consume_click.v1]__");
        }
        // with_java borrows the live frame exclusively. Worker proxies are
        // rejected, and no reads of a mapping enter the event cache.
        self.query(client, 0, 0)
    }
    /// Whether the mapped input is currently held.
    pub fn is_down(self, client: &Minecraft<'_, '_>) -> crate::Result<bool> {
        self.query(client, 1, 0)
    }
    pub fn is_unbound(self, client: &Minecraft<'_, '_>) -> crate::Result<bool> {
        self.query(client, 2, 0)
    }
    pub fn is_default(self, client: &Minecraft<'_, '_>) -> crate::Result<bool> {
        self.query(client, 3, 0)
    }
    /// Whether Fabric currently considers the context active.
    pub fn is_active(self, client: &Minecraft<'_, '_>) -> crate::Result<bool> {
        self.query(client, 4, 0)
    }
    /// Distinct actions sharing a bound input and overlapping Fabric contexts.
    pub fn conflicts_with(self, client: &Minecraft<'_, '_>, other: Mapping) -> crate::Result<bool> {
        self.query(client, 5, other.0)
    }
}

enum Phase {
    Closed,
    Registering {
        owner: &'static str,
        names: BTreeSet<Box<str>>,
        bytes: Vec<u8>,
    },
    Ready(Vec<u8>),
}
thread_local! { static PHASE: RefCell<Phase> = const { RefCell::new(Phase::Closed) }; }

fn register(binding: Binding, id: &str) -> Result<Mapping, RegistrationError> {
    PHASE.with_borrow_mut(|phase| {
        let Phase::Registering {
            owner,
            names,
            bytes,
        } = phase
        else {
            return Err(RegistrationError::OutsideInitializer);
        };
        let (mod_id, action) = id.split_once(':').ok_or(RegistrationError::InvalidName)?;
        if mod_id != *owner {
            return Err(RegistrationError::ForeignNamespace);
        }
        if !(1..=255).contains(&action.len())
            || !action
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
        {
            return Err(RegistrationError::InvalidName);
        }
        let key = binding.input.name()?;
        if names.contains(action) {
            return Err(RegistrationError::Duplicate);
        }
        if bytes.len() + 4 + action.len() + key.len() > 65536 {
            return Err(RegistrationError::DescriptorFull);
        }
        let slot = Mapping(names.len() as i32);
        names.insert(action.into());
        for field in [action, key.as_str()] {
            bytes.push(field.len() as u8);
            bytes.extend_from_slice(field.as_bytes());
        }
        bytes.extend([binding.category as u8, binding.context as u8]);
        Ok(slot)
    })
}

pub(crate) fn initialize(
    owner: &'static str,
    run: impl FnOnce() -> i32 + std::panic::UnwindSafe,
) -> i32 {
    if !PHASE.with_borrow(|p| matches!(p, Phase::Closed)) {
        return -2;
    }
    PHASE.set(Phase::Registering {
        owner,
        names: BTreeSet::new(),
        bytes: b"RFK1".to_vec(),
    });
    let result = fabric_runtime::contain_unwind(run).unwrap_or(-2);
    let Phase::Registering { bytes, .. } = PHASE.replace(Phase::Closed) else {
        return -2;
    };
    if result >= 0 {
        PHASE.set(Phase::Ready(bytes));
    }
    result
}

#[doc(hidden)]
pub fn definitions(out: &mut [u8]) -> i32 {
    PHASE.with_borrow_mut(|phase| {
        let Phase::Ready(bytes) = phase else {
            return -1;
        };
        let len = bytes.len();
        let Some(target) = out.get_mut(..len) else {
            return -1;
        };
        target.copy_from_slice(bytes);
        *phase = Phase::Closed;
        len as i32
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use RegistrationError::*;
    const KEY: Binding = Binding::new(Input::Letter('A'))
        .category(Category::Mod)
        .context(Context::All);
    #[test]
    fn transactional_registration() {
        let mut out = [0; 64];
        assert_eq!(register(KEY, "m:test"), Err(OutsideInitializer));
        assert_eq!(
            initialize("m", || {
                assert_eq!(initialize("m", || 0), -2);
                assert_eq!(register(KEY, "x:test"), Err(ForeignNamespace));
                for bad in ["m:", "m:x/y", "m:a:b", "m:A", "m:x.z"] {
                    assert_eq!(register(KEY, bad), Err(InvalidName));
                }
                assert_eq!(register(KEY, "m:action"), Ok(Mapping(0)));
                assert_eq!(register(KEY, "m:action"), Err(Duplicate));
                assert_eq!(register(KEY, "m:also"), Ok(Mapping(1)));
                assert_eq!(
                    std::thread::spawn(|| register(KEY, "m:wrong"))
                        .join()
                        .unwrap(),
                    Err(OutsideInitializer)
                );
                0
            }),
            0
        );
        assert_eq!(definitions(&mut []), -1);
        let n = definitions(&mut out);
        assert_eq!(
            &out[..n as usize],
            b"RFK1\x06action\x0ekey.keyboard.a\x00\x02\x04also\x0ekey.keyboard.a\x00\x02"
        );
        assert_eq!(definitions(&mut out), -1);
        assert_eq!(register(KEY, "m:test"), Err(OutsideInitializer));
    }
    #[test]
    fn invalid_input_and_abort() {
        for bad in [
            Input::Function(25),
            Input::Function(0),
            Input::Mouse(0),
            Input::Mouse(9),
            Input::Letter('é'),
            Input::Digit(10),
        ] {
            assert_eq!(bad.name(), Err(InvalidInput));
        }
        assert_eq!(Input::Mouse(3).name().unwrap(), "key.mouse.right");
        assert_eq!(Input::Function(24).name().unwrap(), "key.keyboard.f24");
        assert_eq!(
            initialize("m", || {
                register(KEY, "m:key").unwrap();
                -1
            }),
            -1
        );
        assert_eq!(definitions(&mut [0; 64]), -1);
        assert_eq!(initialize("m", || 0), 0);
        assert_eq!(definitions(&mut [0; 4]), 4);
    }
    #[test]
    fn bounded_keys() {
        assert_eq!(
            initialize("m", || {
                for n in 0..512 {
                    let path = format!("m:{n:0255}");
                    if register(KEY, &path) == Err(DescriptorFull) {
                        return 0;
                    }
                }
                -1
            }),
            0
        );
        assert!((64000..=65536).contains(&definitions(&mut [0; 65536])));
    }
}
