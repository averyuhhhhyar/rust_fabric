//! Scope block write behavior without changing a player's session or the level.
use super::Context;
use crate::Result;
use jni::{JValue, jni_sig, jni_str, objects::Auto};

/// Additional controls for ordered block edits. The default matches Minecraft's
/// ordinary block update flags. The level still records dirty chunks, changes to
/// points of interest and changes to light properties, and syncs ticking chunks.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct BlockUpdates {
    /// Notify neighbors and propagate shape changes. Turning this off can leave
    /// unsupported blocks in place and redstone circuits out of date.
    pub neighbors: bool,
    /// Run the new state's on-place callback and wire shape updates.
    pub on_place: bool,
    /// Ask Minecraft to update the state from adjacent shapes before writing it.
    /// If this changes a tagged state, skip the row to keep its payload valid.
    pub validate: bool,
    /// Let the level recalculate mob paths. When false, request client
    /// synchronization directly from the chunk source instead.
    pub entity_ai: bool,
    /// Request an extra light check after a change. Minecraft still schedules
    /// its normal checks when emissivity or opacity changes.
    pub check_light: bool,
}

impl Default for BlockUpdates {
    fn default() -> Self {
        Self {
            neighbors: true,
            on_place: true,
            validate: false,
            entity_ai: true,
            check_light: false,
        }
    }
}

impl BlockUpdates {
    fn options(self) -> i32 {
        // Keep in sync with ServerCommands.java.in.
        i32::from(!self.neighbors)
            | (i32::from(!self.on_place) << 1)
            | (i32::from(self.validate) << 2)
            | (i32::from(!self.entity_ai) << 3)
            | (i32::from(self.check_light) << 4)
    }
}

impl Context<'_, '_> {
    /// Run a group of block writes with the given update policy.
    ///
    /// Only the callback's block batches are affected, including nested
    /// [Self::with_level] calls. Scopes can nest, and returning an error or
    /// unwinding restores the outer policy. This does not control writes made
    /// by neighbors, custom Java code or other mods.
    pub fn with_block_updates<R>(
        &mut self,
        policy: BlockUpdates,
        run: impl FnOnce(&mut Context<'_, '_>) -> Result<R>,
    ) -> Result<R> {
        if !fabric_bindings::SERVER_BLOCK_UPDATES {
            fabric_bindings::omitted::<()>("__rustfabric_use_v2[server.block_updates]__")?;
        }
        let child = Auto::new(
            self.env
                .call_method(
                    self.raw,
                    jni_str!("withBlockUpdates"),
                    jni_sig!("(I)Ljava/lang/Object;"),
                    &[JValue::Int(policy.options())],
                )?
                .l()?,
        );
        run(&mut Context {
            env: self.env,
            bridge: self.bridge,
            raw: &child,
            redirected: self.redirected,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_writes_are_the_zero_option_policy() {
        assert_eq!(BlockUpdates::default().options(), 0);
        for options in 0..32 {
            let policy = BlockUpdates {
                neighbors: options & 1 == 0,
                on_place: options & 2 == 0,
                validate: options & 4 != 0,
                entity_ai: options & 8 == 0,
                check_light: options & 16 != 0,
            };
            assert_eq!(policy.options(), options);
        }
    }
}
