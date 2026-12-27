// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.command.util;

import com.sk89q.worldedit.entity.metadata.EntityProperties;
import com.sk89q.worldedit.function.EntityFunction;
import dev.rustfabric.worldedit.EntityFilters;
import java.nio.charset.StandardCharsets;

public class EntityRemover {
    public enum Type {
        ALL {
            @Override boolean matches(EntityProperties e) {
                return EntityFilterBridge.matches(e, EntityFilterBridge.removal(ordinal()));
            }
        },
        PROJECTILES { @Override boolean matches(EntityProperties e) { return e.isProjectile(); } },
        ITEMS { @Override boolean matches(EntityProperties e) { return e.isItem(); } },
        FALLING_BLOCKS { @Override boolean matches(EntityProperties e) { return e.isFallingBlock(); } },
        PAINTINGS { @Override boolean matches(EntityProperties e) { return e.isPainting(); } },
        ITEM_FRAMES { @Override boolean matches(EntityProperties e) { return e.isItemFrame(); } },
        BOATS { @Override boolean matches(EntityProperties e) { return e.isBoat(); } },
        MINECARTS { @Override boolean matches(EntityProperties e) { return e.isMinecart(); } },
        TNT { @Override boolean matches(EntityProperties e) { return e.isTNT(); } },
        XP_ORBS { @Override boolean matches(EntityProperties e) { return e.isExperienceOrb(); } };

        private static final Type[] TYPES = values();

        abstract boolean matches(EntityProperties entity);

        static boolean testFacet(int bit, EntityProperties entity) {
            return TYPES[bit + 1].matches(entity); // ALL occupies ordinal zero.
        }

        public static Type findByPattern(String name) {
            int index = EntityFilters.remover(name.getBytes(StandardCharsets.UTF_8));
            return index < 0 ? null : TYPES[index];
        }

        public boolean matches(String name) { return findByPattern(name) == this; }
    }

    private final Type type;

    private EntityRemover(Type type) { this.type = type; }

    public static EntityRemover fromString(String name) {
        var type = Type.findByPattern(name);
        if (type == null) {
            throw new IllegalArgumentException(
                "Acceptable types: projectiles, items, paintings, itemframes, boats, minecarts, tnt, xp, or all");
        }
        return new EntityRemover(type);
    }

    public EntityFunction createFunction() {
        int plan = EntityFilterBridge.removal(type.ordinal());
        return entity -> {
            if (!EntityFilterBridge.matches(entity.getFacet(EntityProperties.class), plan)) return false;
            entity.remove();
            return true;
        };
    }
}
