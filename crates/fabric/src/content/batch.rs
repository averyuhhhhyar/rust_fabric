//! Bounded immutable descriptors owned by the common initializer. A separate
//! slot for each format keeps unselected registrations out of the executable.
use super::RegistrationError;
use std::{cell::RefCell, collections::BTreeSet, thread::LocalKey};

enum Phase {
    Closed,
    Registering {
        owner: &'static str,
        names: BTreeSet<Box<str>>,
        bytes: Vec<u8>,
    },
    Ready(Vec<u8>),
}

pub(super) struct Batch(RefCell<Phase>);

impl Batch {
    pub(super) const fn new() -> Self {
        Self(RefCell::new(Phase::Closed))
    }

    pub(super) fn initialize(
        key: &'static LocalKey<Self>,
        owner: &'static str,
        magic: &[u8; 4],
        run: impl FnOnce() -> i32,
    ) -> i32 {
        key.with(|batch| {
            let phase = &batch.0;
            if !matches!(*phase.borrow(), Phase::Closed) {
                return -2;
            }
            phase.replace(Phase::Registering {
                owner,
                names: BTreeSet::new(),
                bytes: magic.to_vec(),
            });
            // No borrow spans user code, including nested registration.
            let status = run();
            let Phase::Registering { bytes, .. } = phase.replace(Phase::Closed) else {
                return -2;
            };
            if status >= 0 {
                phase.replace(Phase::Ready(bytes));
            }
            status
        })
    }

    // Encode u16-length-prefixed names, then a format-specific text field
    // (menus only), one byte for flags/row count, then optional opaque bytes.
    pub(super) fn push(
        &self,
        name: &str,
        text: Option<&str>,
        flags: u8,
    ) -> Result<i32, RegistrationError> {
        self.push_record(name, text, flags, &[])
    }

    pub(super) fn push_record(
        &self,
        name: &str,
        text: Option<&str>,
        flags: u8,
        tail: &[u8],
    ) -> Result<i32, RegistrationError> {
        let mut phase = self.0.borrow_mut();
        let Phase::Registering {
            owner,
            names,
            bytes,
        } = &mut *phase
        else {
            return Err(RegistrationError::OutsideInitializer);
        };
        if !name
            .strip_prefix(*owner)
            .is_some_and(|s| s.starts_with(':'))
        {
            return Err(RegistrationError::ForeignNamespace);
        }
        if let Some(text) = text
            && (!(1..=6).contains(&flags) || text.trim().is_empty() || text.len() > 1024)
        {
            return Err(RegistrationError::InvalidMenu);
        }
        let extras = text.map_or(0, |text| text.len() + 2);
        if name.len() > (1usize << 16).saturating_sub(bytes.len() + extras + 3 + tail.len()) {
            return Err(RegistrationError::DescriptorFull);
        }
        let slot = names.len() as i32;
        if !names.insert(name.into()) {
            return Err(RegistrationError::Duplicate);
        }
        for field in std::iter::once(name).chain(text) {
            bytes.extend((field.len() as u16).to_be_bytes());
            bytes.extend_from_slice(field.as_bytes());
        }
        bytes.push(flags);
        bytes.extend_from_slice(tail);
        Ok(slot)
    }

    // A zero-length primary name introduces an item lookup target. A
    // target is a reference to an existing item, even in another namespace,
    // and never consumes an exchange-rule slot or its uniqueness check.
    pub(super) fn push_item_target(&self, target: &str) -> Result<(), RegistrationError> {
        let mut phase = self.0.borrow_mut();
        let Phase::Registering { bytes, .. } = &mut *phase else {
            return Err(RegistrationError::OutsideInitializer);
        };
        let len = u16::try_from(target.len()).map_err(|_| RegistrationError::DescriptorFull)?;
        if bytes.len() + 4 + target.len() > 65536 {
            return Err(RegistrationError::DescriptorFull);
        }
        bytes.extend([0, 0]);
        bytes.extend(len.to_be_bytes());
        bytes.extend_from_slice(target.as_bytes());
        Ok(())
    }

    // An edit references an existing key (possibly in another namespace).
    // It does not claim the registry entry. Preserve multiple actions on one
    // key in submission order and refuse an over-limit action atomically.
    pub(super) fn append_action(
        &self,
        target: &str,
        op: u8,
        tail: &[u8],
    ) -> Result<(), RegistrationError> {
        self.append(target, op, tail, false)
    }

    // Protocols can advertise a shared capability in a reserved namespace.
    // Unlike an edit, each declaration still owns its key in this batch.
    pub(super) fn append_declaration(
        &self,
        target: &str,
        op: u8,
        tail: &[u8],
    ) -> Result<(), RegistrationError> {
        self.append(target, op, tail, true)
    }

    fn append(
        &self,
        target: &str,
        op: u8,
        tail: &[u8],
        unique: bool,
    ) -> Result<(), RegistrationError> {
        let mut phase = self.0.borrow_mut();
        let Phase::Registering { bytes, names, .. } = &mut *phase else {
            return Err(RegistrationError::OutsideInitializer);
        };
        if target.len() + 3 + tail.len() > (1 << 16) - bytes.len() {
            return Err(RegistrationError::DescriptorFull);
        }
        if unique && !names.insert(target.into()) {
            return Err(RegistrationError::Duplicate);
        }
        bytes.extend((target.len() as u16).to_be_bytes());
        bytes.extend(target.as_bytes());
        bytes.push(op);
        bytes.extend(tail);
        Ok(())
    }

    pub(super) fn take(&self, out: &mut [u8]) -> i32 {
        let mut phase = self.0.borrow_mut();
        let Phase::Ready(bytes) = &*phase else {
            return -1;
        };
        let n = bytes.len();
        let Some(dst) = out.get_mut(..n) else {
            return -1;
        };
        dst.copy_from_slice(bytes);
        *phase = Phase::Closed;
        n as i32
    }
}
