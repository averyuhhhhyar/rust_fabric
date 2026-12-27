// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.extension.platform.Watchdog;
import com.sk89q.worldedit.fabric.internal.FabricWorldEdit;
import dev.rustfabric.worldedit.mixin.TickTime;
import java.lang.ref.WeakReference;
import java.util.Objects;
import net.minecraft.server.MinecraftServer;
import net.minecraft.util.Util;

/** An edit may advance the vanilla tick deadline only on its dedicated server thread. */
public final class CoreMcWatchdog implements Watchdog {
    private final WeakReference<MinecraftServer> owner;

    public CoreMcWatchdog(MinecraftServer server) {
        owner = new WeakReference<>(Objects.requireNonNull(server));
    }

    @Override public void tick() {
        MinecraftServer server = owner.get();
        if (server != null && server.isSameThread() && server instanceof TickTime clock
                && FabricWorldEdit.getPlatform().owns(server)) {
            clock.rustfabric$setNextTickTimeNanos(Util.getNanos());
        }
    }

    void detach() { owner.clear(); }

    public static boolean check(boolean tick) {
        Watchdog watchdog = FabricWorldEdit.getPlatform().getWatchdog();
        if (watchdog == null) return false;
        if (tick) watchdog.tick();
        return true;
    }
}
