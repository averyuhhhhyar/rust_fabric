//! Registry-specific tag keys with live server membership.
//!
//! A key carries a name, never the members of the tag or the numeric ID of
//! an entry. Keep keys between events. Query them with the current server
//! or level after each reload.
//!
//! ```no_run
//! use fabric::content::{ItemKey, tags::{ConventionalItemTags, TagKey, registry}};
//! use fabric::event::ServerLifecycleEvents;
//!
//! fn register() {
//!     let ore = ItemKey::parse("minecraft:diamond_ore").unwrap();
//!     let custom = TagKey::<registry::Item>::parse("amber:ores").unwrap();
//!     ServerLifecycleEvents::SERVER_STARTED.register_local(move |server| {
//!         if ConventionalItemTags::ORES.contains(server, ore)? {
//!             println!("custom ore: {}", custom.contains(server, ore)?);
//!         }
//!         Ok(())
//!     });
//! }
//! ```
//!
//! Tags and entries from different registries cannot be combined.
//!
//! ```compile_fail
//! use fabric::content::{ItemKey, tags::ConventionalBlockTags};
//! use fabric::minecraft::MinecraftServer;
//! fn invalid(server: &MinecraftServer<'_, '_>, item: ItemKey<'_>) {
//!     let _ = ConventionalBlockTags::ORES.contains(server, item);
//! }
//! ```

use super::{BlockKey, ItemKey, RegistrationError, fluid::FluidKey, mob::MobKey};
use crate::Result;
use jni::{JValue, jni_sig, jni_str, objects::Auto};
use std::{borrow::Cow, marker::PhantomData};

/// Both game rules and registry lookups take the server or a server level.
pub use super::RuleTarget as TagTarget;

mod sealed {
    pub trait Registry {
        const KIND: i32;
        fn selected() -> crate::Result<()>;
    }
}

/// Registry markers used by [TagKey] and [EntryKey]. There are no global
/// registry references. These markers cannot be instantiated.
pub mod registry {
    macro_rules! registry {
        ($ty:ident, $id:literal, $flag:ident, $marker:literal) => {
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
            pub enum $ty {}

            impl super::sealed::Registry for $ty {
                const KIND: i32 = $id;
                fn selected() -> crate::Result<()> {
                    if fabric_bindings::$flag {
                        Ok(())
                    } else {
                        fabric_bindings::omitted(concat!(
                            "__rustfabric_use_v2[content.tag_",
                            $marker,
                            "]__"
                        ))
                    }
                }
            }
        };
    }

    registry!(Item, 0, TAG_ITEM, "item");
    registry!(Block, 1, TAG_BLOCK, "block");
    registry!(Fluid, 2, TAG_FLUID, "fluid");
    registry!(EntityType, 3, TAG_ENTITY_TYPE, "entity_type");
    registry!(Biome, 4, TAG_BIOME, "biome");
    registry!(Enchantment, 5, TAG_ENCHANTMENT, "enchantment");
    registry!(Potion, 6, TAG_POTION, "potion");
    registry!(Structure, 7, TAG_STRUCTURE, "structure");
}

/// A validated entry name, scoped to one registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EntryKey<'a, T>(&'a str, PhantomData<T>);

impl<'a, T: sealed::Registry> EntryKey<'a, T> {
    // Fabric already supplied a canonical Identifier. Unlike an author-owned
    // asset declaration, this may refer to another mod's non-asset resource.
    pub(super) const fn from_registry(name: &'a str) -> Self {
        Self(name, PhantomData)
    }

    /// Parse a qualified name without resolving or caching a game object.
    pub fn parse(name: &'a str) -> std::result::Result<Self, RegistrationError> {
        ItemKey::parse(name)?;
        Ok(Self(name, PhantomData))
    }

    pub const fn as_str(&self) -> &'a str {
        self.0
    }
}

macro_rules! entry {
    ($key:ident => $kind:ident) => {
        impl<'a> From<$key<'a>> for EntryKey<'a, registry::$kind> {
            fn from(key: $key<'a>) -> Self {
                Self(key.as_str(), PhantomData)
            }
        }
    };
}
entry!(ItemKey => Item);
entry!(BlockKey => Block);
entry!(MobKey => EntityType);
entry!(FluidKey => Fluid);

/// A resource name scoped to a registry, independent of pack contents.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TagKey<T>(Cow<'static, str>, PhantomData<T>);

impl<T: sealed::Registry> TagKey<T> {
    const fn known(name: &'static str) -> Self {
        Self(Cow::Borrowed(name), PhantomData)
    }

    /// Parse a qualified tag name without the recipe or command `#` prefix.
    /// String literals and generated constants require no allocation.
    pub fn parse(
        name: impl Into<Cow<'static, str>>,
    ) -> std::result::Result<Self, RegistrationError> {
        let name = name.into();
        ItemKey::parse(&name)?;
        Ok(Self(name, PhantomData))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Query the live holder on its owner thread. Missing names and absent
    /// tags return false, including names in a defaulted registry.
    pub fn contains<'a>(
        &self,
        target: &impl TagTarget,
        entry: impl Into<EntryKey<'a, T>>,
    ) -> Result<bool> {
        T::selected()?;
        let entry = entry.into();
        target.access(|java, object| {
            let tag = Auto::new(java.env.new_string(self.as_str())?);
            let name = Auto::new(java.env.new_string(entry.as_str())?);
            java.env
                .call_static_method(
                    java.bridge,
                    jni_str!("inTag"),
                    jni_sig!("(Ljava/lang/Object;ILjava/lang/String;Ljava/lang/String;)Z"),
                    &[
                        JValue::Object(object),
                        JValue::Int(T::KIND),
                        JValue::Object(&tag),
                        JValue::Object(&name),
                    ],
                )?
                .z()
        })
    }
}

/// Fabric pairs a block tag with an item tag. The names can differ.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BlockItemTagId {
    pub block: TagKey<registry::Block>,
    pub item: TagKey<registry::Item>,
}

impl BlockItemTagId {
    const fn known(block: &'static str, item: &'static str) -> Self {
        Self {
            block: TagKey::known(block),
            item: TagKey::known(item),
        }
    }
}

// Arrays such as COLOR_DYED use the original Minecraft dye order.
include!("../../../fabric-bindings/src/tag_api.rs");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convention_tags_keep_distinct_registry_names_and_colors() {
        let pair = ConventionalBlockItemTags::SKULLS;
        assert_eq!(pair.block, ConventionalBlockTags::SKULLS);
        assert_eq!(pair.block.as_str(), "c:skulls");
        assert_eq!(pair.item.as_str(), "minecraft:skulls");
        assert_eq!(
            ConventionalBlockItemTags::COLOR_DYED[0].block,
            ConventionalBlockTags::WHITE_DYED
        );
        assert_eq!(
            ConventionalItemTags::COLOR_DYES[15],
            ConventionalItemTags::BLACK_DYES
        );
        assert_eq!(
            ConventionalItemTags::ORES,
            TagKey::parse(String::from("c:ores")).unwrap()
        );
    }

    #[test]
    fn entry_keys_are_typed_and_validate_before_java_access() {
        let key = EntryKey::from(ItemKey::parse("amber:gem").unwrap());
        assert_eq!(key, EntryKey::<registry::Item>::parse("amber:gem").unwrap());
        for invalid in ["gem", "#c:ores", "C:ores", "c:../ores", "c:a//b"] {
            assert_eq!(
                TagKey::<registry::Item>::parse(invalid),
                Err(RegistrationError::InvalidKey)
            );
            assert_eq!(
                EntryKey::<registry::Item>::parse(invalid),
                Err(RegistrationError::InvalidKey)
            );
        }
    }
}
