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

fn command_source<'a>(env: &mut jni::Env<'a>, context: &JObject<'_>) -> Result<JObject<'a>> {
    env.call_method(
        context,
        jni_str!("commandSource"),
        jni_sig!("()Lnet/minecraft/commands/CommandSourceStack;"),
        &[],
    )?
    .l()
}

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
            let source = command_source(env, self.raw)?;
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

    /// Run an execution between two synchronous Java observations. `begin`
    /// borrows the original command source and Brigadier input (including
    /// skipped characters and redirects). Return a local Java value to pass
    /// to `finish`, or null to run without a second observation. The second
    /// argument to `run` reports whether the token is present. Recheck any
    /// mutable authorization after observers can change it. This requires
    /// the context directly passed to an execution handler, before switching
    /// levels or changing block update options. It never grants permissions.
    ///
    /// `begin` failure prevents execution. A failed `run` skips `finish`.
    /// A `finish` failure is propagated without retrying or undoing execution.
    /// Return JNI errors immediately, including when Java throws. All three
    /// stages share one local frame, popped on error or unwinding. The frame
    /// holds no registry lock. Nested calls have separate frames and should
    /// be bounded by the caller if observers can issue more commands.
    ///
    /// ```compile_fail
    /// use fabric::{Result, java::JObject, server::commands::Context};
    /// fn escape(source: &mut Context) -> Result<JObject<'static>> {
    ///     source.with_command_java(
    ///         |java, actor, _| java.env.new_local_ref(actor),
    ///         |_, _| Ok(JObject::null()),
    ///         |java, token, _| {
    ///             let _: JObject<'static> = java.env.new_local_ref(token)?;
    ///             Ok(())
    ///         },
    ///     )
    /// }
    /// ```
    pub fn with_command_java<R>(
        &mut self,
        begin: impl for<'a> FnOnce(&mut Java<'_, 'a>, &JObject<'a>, &JString<'a>) -> Result<JObject<'a>>,
        run: impl FnOnce(&mut Context<'_, '_>, bool) -> Result<R>,
        finish: impl for<'a> FnOnce(&mut Java<'_, 'a>, &JObject<'a>, &R) -> Result<()>,
    ) -> Result<R> {
        if !fabric_bindings::SERVER_COMMAND_JAVA {
            fabric_bindings::omitted::<()>("__rustfabric_use_v2[server.command_java]__")?;
        }
        self.env.with_local_frame(16, |env| {
            let source = command_source(env, self.raw)?;
            let input = env
                .call_method(
                    self.raw,
                    jni_str!("commandInput"),
                    jni_sig!("()Ljava/lang/String;"),
                    &[],
                )?
                .l()?;
            if input.is_null() {
                return Err(invalid());
            }
            let input = env.cast_local::<JString>(input)?;
            let bridge = env.new_local_ref(self.bridge)?;
            let raw = env.new_local_ref(self.raw)?;
            let token = begin(
                &mut Java {
                    env,
                    bridge: &bridge,
                },
                &source,
                &input,
            )?;
            let result = run(
                &mut Context {
                    env,
                    bridge: &bridge,
                    raw: &raw,
                    redirected: self.redirected,
                },
                !token.is_null(),
            )?;
            if !token.is_null() {
                finish(
                    &mut Java {
                        env,
                        bridge: &bridge,
                    },
                    &token,
                    &result,
                )?;
            }
            Ok(result)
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
