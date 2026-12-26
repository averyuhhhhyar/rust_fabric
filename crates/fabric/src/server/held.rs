//! A command publishes an actor's item keys once. The interaction adapter
//! resolves them against the running server's item registry and checks the
//! entry stack in Java. No live game state is passed to another thread.
use super::commands::Context;
use crate::{Result, event::HeldItems};
use jni::{JValue, jni_sig, jni_str, objects::Auto};

fn encode(keys: impl IntoIterator<Item = impl AsRef<str>>) -> Option<String> {
    // A malformed or oversized list must never leave the old gate active.
    // Keep the command's one-time JNI payload bounded even for a lazy iterator.
    let mut payload = String::new();
    for (index, key) in keys.into_iter().enumerate() {
        let key = key.as_ref();
        if index >= 1024 || key.is_empty() || key.len() > 512 || key.contains(['\n', '\r', '\0']) {
            return None;
        }
        if index != 0 {
            payload.push('\n');
        }
        payload.push_str(key);
    }
    Some(payload)
}

impl Context<'_, '_> {
    /// Publish the complete list of held items of interest to this player.
    /// An empty list disables that slot until republished or forgotten.
    ///
    /// Returns false if there is no selected slot or player, the command
    /// runs in another level, a key is unknown, or the list exceeds 1024
    /// keys or 512 bytes per key. A level mismatch or invalid list forgets
    /// the old rule so callbacks can perform their own live checks again.
    pub fn publish_items<const SLOT: u16>(
        &mut self,
        target: &HeldItems<SLOT>,
        keys: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Result<bool> {
        if !fabric_bindings::SERVER_HELD_FILTERS {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.held_filters]__");
        }
        let Some(keys) = encode(keys) else {
            self.forget_items(target)?;
            return Ok(false);
        };
        let text = Auto::new(self.env.new_string(keys)?);
        self.env
            .call_method(
                self.raw,
                jni_str!("publishItems"),
                jni_sig!("(ILjava/lang/String;)Z"),
                &[JValue::Int(i32::from(SLOT)), JValue::Object(&text)],
            )?
            .z()
    }

    /// Restore normal callback delivery for this player and slot.
    pub fn forget_items<const SLOT: u16>(&mut self, _: &HeldItems<SLOT>) -> Result<()> {
        self.forget_slot(SLOT, false)
    }

    /// Forget this slot for every player on this server, for example after
    /// changing a mod's settings. Other servers and slots are independent.
    pub fn clear_published_items<const SLOT: u16>(&mut self, _: &HeldItems<SLOT>) -> Result<()> {
        self.forget_slot(SLOT, true)
    }

    fn forget_slot(&mut self, slot: u16, all: bool) -> Result<()> {
        if !fabric_bindings::SERVER_HELD_FILTERS {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.held_filters]__");
        }
        self.env.call_method(
            self.raw,
            jni_str!("forgetItems"),
            jni_sig!("(IZ)V"),
            &[JValue::Int(i32::from(slot)), JValue::Bool(all)],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn publish_one_bounded_payload_or_invalidate_the_previous_keys() {
        assert_eq!(
            encode(["minecraft:stick", "mod:tools/hammer"]).as_deref(),
            Some("minecraft:stick\nmod:tools/hammer")
        );
        assert_eq!(encode(std::iter::empty::<String>()), Some(String::new()));
        for invalid in ["", "a\nb", "\0", "abc\rdef"] {
            assert_eq!(encode(["minecraft:compass", invalid]), None);
        }
        assert!(encode(["a".repeat(512)]).is_some());
        assert!(encode(["a".repeat(513)]).is_none());
        assert!(encode(std::iter::repeat_n("key", 1024)).is_some());
        assert!(encode(std::iter::repeat("key")).is_none());
    }
}
