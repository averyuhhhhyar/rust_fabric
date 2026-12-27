//! Borrow another loaded dimension without moving an actor or holding a level reference.
use super::{Context, invalid};
use crate::{
    Result,
    java::{JObject, Java},
};
use jni::{
    JValue, jni_sig, jni_str,
    objects::{Auto, JObjectArray, JString},
};

/// An owned description. Resolve the dimension key again when applying work:
/// a data pack or another mod can add or unload levels.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LevelInfo {
    /// Resource key of the loaded level, for example minecraft:overworld.
    pub dimension: String,
    /// Resource key of its dimension type. Several levels can share a type.
    pub dimension_type: String,
    /// Display name from the server's save data.
    pub name: String,
}

impl Context<'_, '_> {
    /// Read the server's current level descriptors in iteration order.
    /// Does not initialize any registry lookup tables or load chunks.
    pub fn levels(&mut self) -> Result<Vec<LevelInfo>> {
        if !fabric_bindings::SERVER_LEVELS {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.levels]__");
        }
        let rows = self
            .env
            .call_method(
                self.raw,
                jni_str!("levels"),
                jni_sig!("()[Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let rows = Auto::new(self.env.cast_local::<JObjectArray<JString>>(rows)?);
        let count = rows.len(self.env)?;
        if !count.is_multiple_of(3) {
            return Err(invalid());
        }
        let mut levels = Vec::with_capacity(count / 3);
        let mut read = |i| {
            let item = Auto::new(rows.get_element(self.env, i)?);
            item.try_to_string(self.env)
        };
        for i in (0..count).step_by(3) {
            levels.push(LevelInfo {
                dimension: read(i)?,
                dimension_type: read(i + 1)?,
                name: read(i + 2)?,
            });
        }
        Ok(levels)
    }

    /// Call a typed Java binding with this command's current Minecraft
    /// `ServerLevel`. Inside [`Self::with_level`] this is the selected level,
    /// even when the player stays in another dimension.
    ///
    /// The callback runs exclusively on the owning server thread with a
    /// fresh JNI local frame. Only return owned data. Propagate errors
    /// immediately so a pending Java exception reaches the original caller.
    /// Java code can mutate this level. Check permissions before invoking it.
    ///
    /// ```compile_fail
    /// use fabric::{Result, java::JObject, server::commands::Context};
    /// fn escape(source: &mut Context) -> Result<JObject<'static>> {
    ///     source.with_level_java(|java, level| java.env.new_local_ref(level))
    /// }
    /// ```
    /// ```compile_fail
    /// use fabric::{Result, server::commands::Context};
    /// fn reenter(source: &mut Context) -> Result<String> {
    ///     source.with_level_java(|_, _| source.dimension())
    /// }
    /// ```
    pub fn with_level_java<R>(
        &mut self,
        run: impl for<'local> FnOnce(&mut Java<'_, 'local>, &JObject<'local>) -> Result<R>,
    ) -> Result<R> {
        if !fabric_bindings::SERVER_LEVEL_JAVA {
            // Discovery must also retain generated methods inside the closure.
            fabric_bindings::omitted::<()>("__rustfabric_use_v2[server.level_java]__")?;
        }
        self.env.with_local_frame(16, |env| {
            let level = env
                .call_method(
                    self.raw,
                    jni_str!("commandLevel"),
                    jni_sig!("()Lnet/minecraft/server/level/ServerLevel;"),
                    &[],
                )?
                .l()?;
            let bridge = env.new_local_ref(self.bridge)?;
            run(
                &mut Java {
                    env,
                    bridge: &bridge,
                },
                &level,
            )
        })
    }

    /// Borrow this command's actual Minecraft `CommandSourceStack`. This
    /// preserves the executing actor, permission set and feedback target,
    /// including redirected commands, console and delegated dispatch.
    ///
    /// The callback runs exclusively on the owning thread in a fresh JNI
    /// local frame. Return only owned data and propagate errors immediately.
    /// Check permissions before any Java calls with side effects.
    ///
    /// ```compile_fail
    /// use fabric::{Result, java::JObject, server::commands::Context};
    /// fn escape(context: &mut Context) -> Result<JObject<'static>> {
    ///     context.with_source_java(|java, source| Ok(java.env.new_local_ref(source)?))
    /// }
    /// ```
    /// ```compile_fail
    /// use fabric::{Result, java::Java, server::commands::Context};
    /// fn escape(context: &mut Context) -> Result<&'static mut Java<'static, 'static>> {
    ///     context.with_source_java(|java, _| Ok(java))
    /// }
    /// ```
    /// ```compile_fail
    /// use fabric::{Result, server::commands::Context};
    /// fn reenter(context: &mut Context) -> Result<String> {
    ///     context.with_source_java(|_, _| context.dimension())
    /// }
    /// ```
    pub fn with_source_java<R>(
        &mut self,
        run: impl for<'local> FnOnce(&mut Java<'_, 'local>, &JObject<'local>) -> Result<R>,
    ) -> Result<R> {
        if !fabric_bindings::SERVER_SOURCE_JAVA {
            fabric_bindings::omitted::<()>("__rustfabric_use_v2[server.source_java]__")?;
        }
        self.env.with_local_frame(16, |env| {
            let source = env
                .call_method(
                    self.raw,
                    jni_str!("commandSource"),
                    jni_sig!("()Lnet/minecraft/commands/CommandSourceStack;"),
                    &[],
                )?
                .l()?;
            let bridge = env.new_local_ref(self.bridge)?;
            run(
                &mut Java {
                    env,
                    bridge: &bridge,
                },
                &source,
            )
        })
    }

    /// Read or edit another loaded dimension for the duration of a callback.
    /// Keeps the source position in absolute blocks, without portal scaling.
    /// The player, permissions, inventory, and reply destination do not change.
    /// A malformed or unloaded key returns None without invoking the callback.
    pub fn with_level<R>(
        &mut self,
        key: &str,
        run: impl FnOnce(&mut Context<'_, '_>) -> Result<R>,
    ) -> Result<Option<R>> {
        if !fabric_bindings::SERVER_WITH_LEVEL {
            fabric_bindings::omitted::<()>("__rustfabric_use_v2[server.with_level]__")?;
        }
        let key = Auto::new(self.env.new_string(key)?);
        let level = Auto::new(
            self.env
                .call_method(
                    self.raw,
                    jni_str!("withLevel"),
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                    &[JValue::Object(&key)],
                )?
                .l()?,
        );
        if level.is_null() {
            return Ok(None);
        }
        run(&mut Context {
            env: self.env,
            bridge: self.bridge,
            raw: &level,
            redirected: self.redirected,
        })
        .map(Some)
    }
}
