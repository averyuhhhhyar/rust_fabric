// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Owner-thread callbacks. Never store a Java server handle in Rust or hand
//! one to a worker. The stop fallback covers aborts before SERVER_STARTED.

use crate::local_session::expiry;
use fabric::{
    event::{ServerLifecycleEvents, ServerPlayerEvents, ServerTickEvents},
    java::{JObject, Java},
};

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "configRoot"
)]
fn config_root(java: &mut Java) -> fabric::Result<String> {}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "starting",
    descriptor = "(Lnet/minecraft/server/MinecraftServer;Z)V"
)]
fn starting(java: &mut Java, server: &JObject<'_>, cui: bool) -> fabric::Result<()> {}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "started",
    descriptor = "(Lnet/minecraft/server/MinecraftServer;)V"
)]
fn started(java: &mut Java, server: &JObject<'_>) -> fabric::Result<()> {}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "refresh",
    descriptor = "(Lnet/minecraft/server/MinecraftServer;)V"
)]
fn refresh(java: &mut Java, server: &JObject<'_>) -> fabric::Result<()> {}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "stop",
    descriptor = "(Lnet/minecraft/server/MinecraftServer;)V"
)]
fn stop(java: &mut Java, server: &JObject<'_>) -> fabric::Result<()> {}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "tick",
    descriptor = "(Lnet/minecraft/server/MinecraftServer;)I"
)]
fn tick(java: &mut Java, server: &JObject<'_>) -> fabric::Result<i32> {}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "canExpire",
    descriptor = "(Lnet/minecraft/server/MinecraftServer;Ljava/lang/String;)Z"
)]
fn can_expire(java: &mut Java, server: &JObject<'_>, identity: &str) -> fabric::Result<bool> {}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "reload"
)]
pub(crate) fn reload(java: &mut Java) -> fabric::Result<()> {}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "departure",
    descriptor = "(Lnet/minecraft/server/level/ServerPlayer;)Ljava/lang/String;"
)]
fn disconnect(java: &mut Java, player: &JObject<'_>) -> fabric::Result<String> {}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "connected",
    descriptor = "(Lnet/minecraft/server/level/ServerPlayer;)Ljava/lang/String;"
)]
fn connected(java: &mut Java, player: &JObject<'_>) -> fabric::Result<String> {}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "preferenceChanged",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;)V"
)]
pub(crate) fn preference_changed(
    java: &mut Java,
    level: &JObject<'_>,
    id: &str,
) -> fabric::Result<()> {
}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "wandChanged",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;Ljava/lang/String;I)V"
)]
pub(crate) fn wand_changed(
    java: &mut Java,
    level: &JObject<'_>,
    id: &str,
    item: &str,
    action: i32,
) -> fabric::Result<()> {
}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "scriptChanged",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;Ljava/lang/String;)V"
)]
pub(crate) fn script_changed(
    java: &mut Java,
    level: &JObject<'_>,
    id: &str,
    name: &str,
) -> fabric::Result<()> {
}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "drawChanged",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;Z)V"
)]
pub(crate) fn draw_changed(
    java: &mut Java,
    level: &JObject<'_>,
    id: &str,
    enabled: bool,
) -> fabric::Result<()> {
}

struct Maintenance;

impl fabric::event::filter::ServerTickPredicate for Maintenance {
    const CLASS: &'static str = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit";
    const METHOD: &'static str = "tickDue";
}

pub(crate) fn install() {
    ServerLifecycleEvents::SERVER_STARTING.register_local(|server| {
        server.with_java(|java, server| {
            let config = std::path::PathBuf::from(config_root(java)?);
            #[cfg(target_os = "linux")]
            crate::command::chunks::consume(java, server.as_ref(), &config);
            crate::settings::bind(config);
            starting(java, server.as_ref(), crate::command::cui::available())
        })
    });
    ServerLifecycleEvents::SERVER_STARTED
        .register_local(|server| server.with_java(|java, server| started(java, server.as_ref())));
    ServerLifecycleEvents::END_DATA_PACK_RELOAD.register_local(|server, _, success| {
        if success {
            server.with_java(|java, server| refresh(java, server.as_ref()))?;
        }
        Ok(())
    });
    ServerTickEvents::END_SERVER_TICK
        .when_java::<Maintenance>()
        .register_local(|server| {
            server.with_java(|java, server| {
                let grace = tick(java, server.as_ref())?;
                expiry::sweep(grace, |id| can_expire(java, server.as_ref(), id))
            })
        });
    ServerPlayerEvents::JOIN.register_local(|player| {
        let id = player.with_java(|java, raw| connected(java, raw.as_ref()))?;
        if !id.is_empty() {
            expiry::connected(&id);
        }
        Ok(())
    });
    ServerPlayerEvents::LEAVE.register_local(|player| {
        // The platform checks for a replacement both before and after posting
        // the idle event. No session borrow may cross those user callbacks.
        let departure = player.with_java(|java, raw| disconnect(java, raw.as_ref()))?;
        if let Some((id, name)) = departure.split_once('\n') {
            expiry::player_left(id, name);
        }
        Ok(())
    });
    ServerLifecycleEvents::SERVER_STOPPING
        .register_local(|server| server.with_java(|java, server| stop(java, server.as_ref())));
    ServerLifecycleEvents::SERVER_STOPPED
        .register_local(|server| server.with_java(|java, server| stop(java, server.as_ref())));
}
