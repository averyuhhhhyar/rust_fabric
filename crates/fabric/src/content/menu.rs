//! Transient nine-column menus backed by the standard inventory UI.
//! Register in the common initializer and implement a client initializer so
//! the corresponding screen is installed only on the client.
//!
//! ```no_run
//! use fabric::content::{MenuKey, MenuPayload, SimpleMenu};
//! use fabric::minecraft::Player;
//!
//! fn register() {
//!     let key = MenuKey::parse("amber:tray").unwrap();
//!     key.register(SimpleMenu::new(2, "Trade tray")).unwrap();
//! }
//!
//! fn show(player: &Player<'_, '_>) -> fabric::Result<bool> {
//!     MenuKey::parse("amber:tray").unwrap().open(player, MenuPayload(42))
//! }
//! ```
//!
//! Each opening has independent slots. Items return to the owner on close or
//! drop when the inventory is full or the owner disconnected. This is not
//! persistent storage. The opening payload is visible to both sides and
//! must never carry private data.

use super::{ItemKey, RegistrationError};
use crate::{
    Result,
    java::{JObject, Java},
    minecraft::{Player, ServerPlayer, StackSnapshot},
};
use jni::{JValue, jni_sig, jni_str, objects::Auto};
use std::{cell::RefCell, collections::BTreeSet};

/// A signed, mod-defined value sent with the menu opening packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuPayload(pub i32);

/// One zero-based cell of a simple menu. Player inventory slots are excluded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuSlot(u8);

impl MenuSlot {
    /// Select one of up to six rows of nine columns.
    pub const fn at(row: u8, column: u8) -> Option<Self> {
        if row < 6 && column < 9 {
            Some(Self(row * 9 + column))
        } else {
            None
        }
    }

    pub const fn index(self) -> u8 {
        self.0
    }
}

/// A menu definition with a literal title and one to six rows.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct SimpleMenu<'a> {
    rows: u8,
    title: &'a str,
}

impl<'a> SimpleMenu<'a> {
    pub const fn new(rows: u8, title: &'a str) -> Self {
        Self { rows, title }
    }
}

/// A registered menu's namespaced key. It stores no JVM handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MenuKey<'a>(ItemKey<'a>);

mod sealed {
    use super::*;
    pub trait Viewer {
        fn snapshot_slot(&self, key: &str, slot: MenuSlot) -> Result<Option<StackSnapshot>>;

        fn with_viewer<R>(
            &self,
            run: impl for<'a> FnOnce(&mut Java<'_, 'a>, &JObject<'a>) -> Result<R>,
        ) -> Result<R>;
    }
}

/// The live player or server player for this menu. Parallel worker views
/// and network callbacks running off the owner thread cannot open menus.
pub trait MenuViewer: sealed::Viewer {}

macro_rules! viewer {
    ($name:ident) => {
        impl MenuViewer for $name<'_, '_> {}
        impl sealed::Viewer for $name<'_, '_> {
            fn snapshot_slot(&self, key: &str, slot: MenuSlot) -> Result<Option<StackSnapshot>> {
                fabric_bindings::menu_slot(self, key, slot.index())
            }

            fn with_viewer<R>(
                &self,
                run: impl for<'a> FnOnce(&mut Java<'_, 'a>, &JObject<'a>) -> Result<R>,
            ) -> Result<R> {
                self.with_java(|java, player| run(java, player.as_ref()))
            }
        }
    };
}

viewer!(Player);
viewer!(ServerPlayer);

impl<'a> MenuKey<'a> {
    pub fn parse(name: &'a str) -> std::result::Result<Self, RegistrationError> {
        ItemKey::parse(name).map(Self)
    }

    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }

    /// Register once during this mod's common initialization.
    pub fn register(self, menu: SimpleMenu<'_>) -> std::result::Result<Self, RegistrationError> {
        if !fabric_bindings::CONTENT_MENUS {
            let _: Result<()> = fabric_bindings::omitted("__rustfabric_use_v2[content.menus]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        register(self, menu)?;
        Ok(self)
    }

    /// Request a new menu for a connected, non-spectating server player.
    /// Returns false if the player cannot open this menu.
    pub fn open(self, player: &impl MenuViewer, data: MenuPayload) -> Result<bool> {
        if !fabric_bindings::CONTENT_MENU_OPEN {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.menus.open.v1]__");
        }
        player.with_viewer(|java, viewer| {
            let name = Auto::new(java.env.new_string(self.as_str())?);
            java.env
                .call_static_method(
                    java.bridge,
                    jni_str!("openMenu"),
                    jni_sig!("(Ljava/lang/Object;Ljava/lang/String;I)Z"),
                    &[
                        JValue::Object(viewer),
                        JValue::Object(&name),
                        JValue::Int(data.0),
                    ],
                )?
                .z()
        })
    }

    /// The current opening payload, or None when this menu is not active.
    pub fn payload(self, player: &impl MenuViewer) -> Result<Option<MenuPayload>> {
        if !fabric_bindings::CONTENT_MENU_PAYLOAD {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.menu_payload]__");
        }
        player.with_viewer(|java, viewer| {
            let name = Auto::new(java.env.new_string(self.as_str())?);
            let reply = java
                .env
                .call_static_method(
                    java.bridge,
                    jni_str!("menuPayload"),
                    jni_sig!("(Ljava/lang/Object;Ljava/lang/String;)J"),
                    &[JValue::Object(viewer), JValue::Object(&name)],
                )?
                .j()?;
            Ok((reply != 0).then_some(MenuPayload(reply as i32)))
        })
    }

    /// Snapshot the current slot. None means there is no matching menu or
    /// this slot falls outside its rows. An empty cell yields an empty stack.
    pub fn slot(self, player: &impl MenuViewer, slot: MenuSlot) -> Result<Option<StackSnapshot>> {
        player.snapshot_slot(self.as_str(), slot)
    }
}

struct Batch {
    owner: &'static str,
    names: BTreeSet<Box<str>>,
    bytes: Vec<u8>,
}

enum Phase {
    Closed,
    Registering(Batch),
    Ready(Vec<u8>),
}

thread_local! {
    static PHASE: RefCell<Phase> = const { RefCell::new(Phase::Closed) };
}

pub(super) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    if !PHASE.with_borrow(|phase| matches!(phase, Phase::Closed)) {
        return -2;
    }
    PHASE.set(Phase::Registering(Batch {
        owner,
        names: BTreeSet::new(),
        bytes: b"RFMN".to_vec(),
    }));
    let status = run();
    let Phase::Registering(batch) = PHASE.replace(Phase::Closed) else {
        return -2;
    };
    if status >= 0 {
        PHASE.set(Phase::Ready(batch.bytes));
    }
    status
}

fn register(key: MenuKey<'_>, menu: SimpleMenu<'_>) -> std::result::Result<(), RegistrationError> {
    PHASE.with_borrow_mut(|phase| {
        let Phase::Registering(batch) = phase else {
            return Err(RegistrationError::OutsideInitializer);
        };
        let name = key.as_str();
        if !name
            .strip_prefix(batch.owner)
            .is_some_and(|s| s.starts_with(':'))
        {
            return Err(RegistrationError::ForeignNamespace);
        }
        if !(1..=6).contains(&menu.rows) || menu.title.trim().is_empty() || menu.title.len() > 1024
        {
            return Err(RegistrationError::InvalidMenu);
        }
        // A key and a UTF-8 title with u16 lengths plus the row count.
        if name.len() > (1usize << 16).saturating_sub(batch.bytes.len() + 5 + menu.title.len()) {
            return Err(RegistrationError::DescriptorFull);
        }
        if !batch.names.insert(name.into()) {
            return Err(RegistrationError::Duplicate);
        }
        for text in [name, menu.title] {
            batch.bytes.extend((text.len() as u16).to_be_bytes());
            batch.bytes.extend_from_slice(text.as_bytes());
        }
        batch.bytes.push(menu.rows);
        Ok(())
    })
}

pub(super) fn take(out: &mut [u8]) -> i32 {
    PHASE.with_borrow_mut(|phase| {
        let Phase::Ready(bytes) = phase else {
            return -1;
        };
        let n = bytes.len();
        let Some(dst) = out.get_mut(..n) else {
            return -1;
        };
        dst.copy_from_slice(bytes);
        *phase = Phase::Closed;
        n as i32
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slots_are_grid_bounded() {
        assert_eq!(MenuSlot::at(0, 0).unwrap().index(), 0);
        assert_eq!(MenuSlot::at(5, 8).unwrap().index(), 53);
        assert_eq!(MenuSlot::at(6, 0), None);
        assert_eq!(MenuSlot::at(0, 9), None);
        assert_eq!(MenuSlot::at(255, 255), None);
    }

    #[test]
    fn menus_are_namespaced_transactional_and_bounded() {
        let key = MenuKey::parse("a:b").unwrap();
        let menu = SimpleMenu::new(1, "Test 🦀");
        assert_eq!(
            register(key, menu),
            Err(RegistrationError::OutsideInitializer)
        );
        assert_eq!(
            initialize("a", || {
                assert_eq!(initialize("a", || 0), -2);
                assert_eq!(
                    register(MenuKey::parse("ab:b").unwrap(), menu),
                    Err(RegistrationError::ForeignNamespace)
                );
                for bad in [
                    SimpleMenu::new(0, "x"),
                    SimpleMenu::new(7, "x"),
                    SimpleMenu::new(2, "\t "),
                    SimpleMenu::new(3, &"x".repeat(1025)),
                ] {
                    assert_eq!(register(key, bad), Err(RegistrationError::InvalidMenu));
                }
                register(key, menu).unwrap();
                assert_eq!(register(key, menu), Err(RegistrationError::Duplicate));
                assert_eq!(
                    std::thread::spawn(move || register(key, menu))
                        .join()
                        .unwrap(),
                    Err(RegistrationError::OutsideInitializer)
                );
                -2
            }),
            -2
        );
        let mut out = [0; 64];
        assert_eq!(take(&mut out), -1);
        assert_eq!(
            initialize("a", || {
                register(key, menu).unwrap();
                0
            }),
            0
        );
        assert_eq!(take(&mut out[..20]), -1);
        assert_eq!(take(&mut out), 21);
        assert_eq!(&out[..21], b"RFMN\0\x03a:b\0\x09Test \xf0\x9f\xa6\x80\x01");
        assert_eq!(take(&mut out), -1);
    }
}
