// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.fabric.internal;

import com.sk89q.worldedit.coremc.CoreMcPermissionsProvider;
import dev.rustfabric.worldedit.Permissions;
import java.util.Objects;
import java.util.concurrent.ConcurrentHashMap;
import net.fabricmc.fabric.api.permission.v1.PermissionContextOwner;
import net.fabricmc.fabric.api.permission.v1.PermissionNode;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerPlayer;

/** Only explicitly registered nodes are retained. Permission decisions remain live. */
public final class FabricPermissionsProvider implements CoreMcPermissionsProvider {
    private final CoreMcPermissionsProvider fallback;
    private final ConcurrentHashMap<String, PermissionNode<Boolean>> registered = new ConcurrentHashMap<>();

    FabricPermissionsProvider(CoreMcPermissionsProvider fallback) {
        this.fallback = Objects.requireNonNull(fallback);
    }

    static Identifier identifierFor(String permission) {
        String encoded = Permissions.identifier(permission);
        return encoded.isEmpty() ? null : Identifier.parse(encoded);
    }

    private static PermissionNode<Boolean> node(String permission) {
        var id = identifierFor(permission);
        return id == null ? null : PermissionNode.of(id);
    }

    @Override
    public void registerPermission(String permission) {
        if (registered.containsKey(permission)) return;
        var node = node(permission);
        if (node != null) registered.putIfAbsent(permission, node);
        fallback.registerPermission(permission);
    }

    @Override
    public boolean hasPermission(ServerPlayer player, String permission) {
        var node = registered.get(permission);
        if (node == null) node = node(permission);
        // Fabric supplies the interface at runtime. javac sees the vanilla player.
        if (node != null && (Object) player instanceof PermissionContextOwner owner) {
            Boolean value = owner.checkPermission(node);
            if (value != null) return value;
        }
        return fallback.hasPermission(player, permission);
    }
}
