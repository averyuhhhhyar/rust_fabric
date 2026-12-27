// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.command.util;

import com.sk89q.worldedit.entity.metadata.EntityProperties;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.function.EntityFunction;

public class CreatureButcher {
    public static final class Flags {
        public static final int PETS = 1;
        public static final int NPCS = 2;
        public static final int ANIMALS = 4;
        public static final int GOLEMS = 8;
        public static final int AMBIENT = 16;
        public static final int TAGGED = 32;
        public static final int ARMOR_STAND = 64;
        public static final int WATER = 128;
        public static final int FRIENDLY = PETS | NPCS | ANIMALS | GOLEMS | AMBIENT | TAGGED | WATER;

        private Flags() {}
    }

    private final Actor player;
    public int flags;

    public CreatureButcher(Actor player) { this.player = player; }

    public void or(int flag, boolean on) {
        if (on) flags |= flag;
    }

    public void or(int flag, boolean on, String permission) {
        or(flag, on);
        if ((flags & flag) != 0 && !player.hasPermission(permission)) flags &= ~flag;
    }

    public EntityFunction createFunction() {
        return entity -> {
            // Read before getFacet: a plugin can change the public flags in either callback.
            int plan = EntityFilterBridge.butcher(flags);
            if (!EntityFilterBridge.matches(entity.getFacet(EntityProperties.class), plan)) return false;
            entity.remove();
            return true;
        };
    }
}
