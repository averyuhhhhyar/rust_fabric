//! Define creative tabs and modify their contents in common initialization.
//!
//! ```no_run
//! use fabric::content::{CreativeTab, ItemKey, TabPlacement, TabVisibility};
//!
//! let gem = ItemKey::parse("amber:gem")?;
//! let tool = ItemKey::parse("amber:wand")?;
//! let samples = CreativeTab::parse("amber:samples")?
//!     .register("itemGroup.amber.samples", gem)?;
//! samples.append(&[gem, tool])?;
//! let diamond = ItemKey::parse("minecraft:diamond")?;
//! CreativeTab::INGREDIENTS.modify(TabPlacement::After(diamond), TabVisibility::Both, &[gem])?;
//! # Ok::<_, fabric::content::RegistrationError>(())
//! ```
//!
//! Define the title translation in your language assets. Tab construction
//! requires your mod's namespace, while edits can target any registered tab.
//! Item identifiers resolve when Minecraft requests the icon or fills a tab.

use super::{CreativeTab, ItemKey, RegistrationError, batch::Batch};
use std::collections::BTreeSet;

/// Position of a whole ordered item set. Fabric appends to a list when its
/// anchor is registered but absent from that list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabPlacement<'a> {
    #[default]
    Append,
    Prepend,
    /// Before the first matching item.
    Before(ItemKey<'a>),
    /// After the last matching item.
    After(ItemKey<'a>),
}

/// Populate the parent tab, its search results, or both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum TabVisibility {
    #[default]
    Both,
    TabOnly,
    SearchOnly,
}

thread_local! {
    static TABS: Batch = const { Batch::new() };
}

pub(super) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    Batch::initialize(&TABS, owner, b"RFT1", run)
}

#[doc(hidden)]
pub fn take(out: &mut [u8]) -> i32 {
    TABS.with(|tabs| tabs.take(out))
}

fn text(out: &mut Vec<u8>, value: &str) -> Result<(), RegistrationError> {
    let length = u16::try_from(value.len()).map_err(|_| RegistrationError::DescriptorFull)?;
    if out.len() + value.len() + 2 > 1 << 16 {
        return Err(RegistrationError::DescriptorFull);
    }
    out.extend(length.to_be_bytes());
    out.extend(value.as_bytes());
    Ok(())
}

impl CreativeTab {
    /// Construct a mod-owned tab. The icon uses the item's default stack.
    pub fn register(self, title_key: &str, icon: ItemKey<'_>) -> Result<Self, RegistrationError> {
        if !fabric_bindings::CONTENT_TAB_CREATE {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.tab_create]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        self.declare(title_key, icon)
    }

    fn declare(self, title: &str, icon: ItemKey<'_>) -> Result<Self, RegistrationError> {
        if title.is_empty()
            || title.len() > 1024
            || title.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(RegistrationError::InvalidTabTitle);
        }
        let mut tail = Vec::new();
        text(&mut tail, title)?;
        text(&mut tail, icon.as_str())?;
        TABS.with(|tabs| tabs.push_record(self.0, None, 0, &tail))?;
        Ok(self)
    }

    /// Append these items to this tab and its search results.
    pub fn append(self, items: &[ItemKey<'_>]) -> Result<Self, RegistrationError> {
        self.modify(TabPlacement::Append, TabVisibility::Both, items)
    }

    /// Submit a nonempty, ordered set of distinct items. The bridge applies
    /// this mod's [super::Item::creative_tab] additions first and then edits
    /// in submission order through one Fabric callback per tab. Parent and
    /// search anchors are matched separately every time the tab is rebuilt.
    pub fn modify(
        self,
        placement: TabPlacement<'_>,
        visibility: TabVisibility,
        items: &[ItemKey<'_>],
    ) -> Result<Self, RegistrationError> {
        if !fabric_bindings::CONTENT_TAB_EDIT {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.tab_edit]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        self.edit(placement, visibility, items)
    }

    fn edit(
        self,
        placement: TabPlacement<'_>,
        visibility: TabVisibility,
        items: &[ItemKey<'_>],
    ) -> Result<Self, RegistrationError> {
        if items.is_empty() {
            return Err(RegistrationError::InvalidTabItems);
        }
        let count = u16::try_from(items.len()).map_err(|_| RegistrationError::DescriptorFull)?;
        let mut tail = vec![visibility as u8];
        let op = match placement {
            TabPlacement::Append => 1,
            TabPlacement::Prepend => 2,
            TabPlacement::Before(anchor) => {
                text(&mut tail, anchor.as_str())?;
                3
            }
            TabPlacement::After(anchor) => {
                text(&mut tail, anchor.as_str())?;
                4
            }
        };
        tail.extend(count.to_be_bytes());
        let mut seen = BTreeSet::new();
        for item in items {
            if !seen.insert(item.as_str()) {
                return Err(RegistrationError::InvalidTabItems);
            }
            text(&mut tail, item.as_str())?;
        }
        TABS.with(|tabs| tabs.append_action(self.0, op, &tail))?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use RegistrationError::*;

    #[test]
    fn definitions_are_owned_and_edits_can_target_external_tabs() {
        let gem = ItemKey::parse("amber:gem").unwrap();
        let title = "itemGroup.amber.gems";
        let tab = CreativeTab::parse("amber:samples").unwrap();
        let other = CreativeTab::INGREDIENTS;
        let before = TabPlacement::Before(gem);
        let both = TabVisibility::Both;
        assert_eq!(tab.declare(title, gem), Err(OutsideInitializer));
        assert_eq!(
            initialize("amber", || {
                assert_eq!(other.declare(title, gem), Err(ForeignNamespace));
                for bad in ["", "  ", "group\nkey", &"x".repeat(1025)] {
                    assert_eq!(tab.declare(bad, gem), Err(InvalidTabTitle));
                }
                assert_eq!(tab.declare(title, gem), Ok(tab));
                assert_eq!(tab.declare(title, gem), Err(Duplicate));
                assert_eq!(other.edit(before, both, &[]), Err(InvalidTabItems));
                assert_eq!(other.edit(before, both, &[gem, gem]), Err(InvalidTabItems));
                let long = format!("amber:{}", "x".repeat(65536));
                let huge = ItemKey::parse(&long).unwrap();
                assert_eq!(other.edit(before, both, &[huge]), Err(DescriptorFull));
                let late = ItemKey::parse("another:late").unwrap();
                assert_eq!(
                    other.edit(before, TabVisibility::TabOnly, &[late]),
                    Ok(other)
                );
                assert_eq!(
                    other.edit(TabPlacement::After(gem), TabVisibility::SearchOnly, &[late]),
                    Ok(other)
                );
                0
            }),
            0
        );
        assert_eq!(other.edit(before, both, &[gem]), Err(OutsideInitializer));
        assert_eq!(take(&mut [0; 4]), -1);
        let mut out = [0; 512];
        let n = take(&mut out);
        assert!(n > 4);
        assert_eq!(&out[..4], b"RFT1");
        assert_eq!(
            out[..n as usize]
                .windows(12)
                .filter(|w| *w == b"another:late")
                .count(),
            2
        );
        assert_eq!(take(&mut out), -1);
    }

    #[test]
    fn failed_initialization_does_not_publish_edits() {
        let gem = ItemKey::parse("amber:gem").unwrap();
        assert_eq!(
            initialize("amber", || {
                CreativeTab::INGREDIENTS
                    .edit(TabPlacement::Prepend, TabVisibility::Both, &[gem])
                    .unwrap();
                -2
            }),
            -2
        );
        assert_eq!(take(&mut [0; 512]), -1);
    }
}
