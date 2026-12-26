// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.fabric.internal;

import dev.rustfabric.worldedit.Permissions;
import net.minecraft.resources.Identifier;

/** Converts the Rust permission result into the Minecraft API's nullable type. */
public final class FabricPermissionsProvider {
    private FabricPermissionsProvider() {}

    static Identifier identifierFor(String permission) {
        String encoded = Permissions.identifier(permission);
        return encoded.isEmpty() ? null : Identifier.parse(encoded);
    }
}
