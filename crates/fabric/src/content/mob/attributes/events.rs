//! Working with existing attribute suppliers and live server-side instances.
use super::Modifier;
use crate::content::mob::MobKey;
use crate::{
    Result,
    content::{AttachmentTarget, ItemKey},
    entity::DefaultAttributeContext,
    minecraft::{LivingEntity, Mob, Player, ServerPlayer},
};
use jni::{JValue, jni_sig, jni_str, objects::Auto};

/// An event-scoped view of a living entity. Game ownership is checked again
/// for every write, including the exact current connection for players.
pub trait AttributeTarget: AttachmentTarget {}
impl AttributeTarget for LivingEntity<'_, '_> {}
impl AttributeTarget for Mob<'_, '_> {}
impl AttributeTarget for Player<'_, '_> {}
impl AttributeTarget for ServerPlayer<'_, '_> {}

impl MobKey<'_> {
    /// Add or replace one base value during Fabric's default attribute event.
    /// Returns false when either key is unknown, the value is nonfinite,
    /// or the target has no registered attribute supplier. Later listeners
    /// can replace this value before the registry freezes.
    pub fn set_base(
        self,
        context: &DefaultAttributeContext<'_, '_>,
        attribute: &str,
        value: f64,
    ) -> Result<bool> {
        if !fabric_bindings::CONTENT_ATTRIBUTE_BASE {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.attributes.base.v1]__");
        }
        if !value.is_finite() || ItemKey::parse(attribute).is_err() {
            return Ok(false);
        }
        context.with_java(|java, object| {
            let target = Auto::new(java.env.new_string(self.as_str())?);
            let name = Auto::new(java.env.new_string(attribute)?);
            java.env
                .call_static_method(
                    java.bridge,
                    jni_str!("attributeBase"),
                    jni_sig!("(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;D)Z"),
                    &[
                        JValue::Object(object.as_ref()),
                        JValue::Object(&target),
                        JValue::Object(&name),
                        JValue::Double(value),
                    ],
                )?
                .z()
        })
    }
}

impl Modifier {
    /// Apply this mod's transient modifier to the current living entity.
    ///
    /// Returns false for stale or client entities, unknown or absent
    /// attributes, invalid or foreign IDs, and collisions. No existing
    /// modifier is replaced. The game does not save transient effects.
    pub fn apply_transient(self, target: &impl AttributeTarget, attribute: &str) -> Result<bool> {
        if !fabric_bindings::CONTENT_ATTRIBUTE_ADD {
            return fabric_bindings::omitted(
                "__rustfabric_use_v2[content.attributes.transient.v1]__",
            );
        }
        self.change(target, attribute, true)
    }

    /// Remove only an exact match for this transient modifier. Intrinsic
    /// mob modifiers and saved modifiers stay in place. Repeated removal
    /// returns false.
    pub fn remove_transient(self, target: &impl AttributeTarget, attribute: &str) -> Result<bool> {
        if !fabric_bindings::CONTENT_ATTRIBUTE_REMOVE {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.attributes.remove.v1]__");
        }
        self.change(target, attribute, false)
    }

    fn change(self, target: &impl AttributeTarget, attribute: &str, add: bool) -> Result<bool> {
        if !self.amount.is_finite()
            || ItemKey::parse(attribute).is_err()
            || ItemKey::parse(self.id).is_err()
        {
            return Ok(false);
        }
        target.access(|java, actor| {
            let name = Auto::new(java.env.new_string(attribute)?);
            let id = Auto::new(java.env.new_string(self.id)?);
            java.env
                .call_static_method(
                    java.bridge,
                    jni_str!("attributeModifier"),
                    jni_sig!("(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;DIZ)Z"),
                    &[
                        JValue::Object(actor),
                        JValue::Object(&name),
                        JValue::Object(&id),
                        JValue::Double(self.amount),
                        JValue::Int(i32::from(self.operation as u8)),
                        JValue::Bool(add),
                    ],
                )?
                .z()
        })
    }
}
