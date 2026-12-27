// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.fabric.internal;

import com.sk89q.worldedit.coremc.internal.CoreMcPlatform;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.server.MinecraftServer;

/** Entry points called by the ordered Rust Fabric lifecycle callbacks. */
public final class FabricWorldEdit {
    private FabricWorldEdit() {}

    private static final class Holder {
        static final FabricPlatform INSTANCE = new FabricPlatform(FabricLoader.getInstance());
    }

    public static CoreMcPlatform getPlatform() { return Holder.INSTANCE; }
    public static String configRoot() { return FabricLoader.getInstance().getConfigDir().toString(); }
    public static void starting(MinecraftServer server, boolean cui) { Holder.INSTANCE.starting(server, cui); }
    public static void started(MinecraftServer server) { Holder.INSTANCE.started(server); }
    public static boolean tickDue(MinecraftServer server) { return Holder.INSTANCE.tickDue(server); }
    public static void tick(MinecraftServer server) { Holder.INSTANCE.tick(server); }
    public static void refresh(MinecraftServer server) { Holder.INSTANCE.refresh(server); }
    public static void stop(MinecraftServer server) { Holder.INSTANCE.stop(server); }
    public static void reload() { Holder.INSTANCE.reload(); }
}
