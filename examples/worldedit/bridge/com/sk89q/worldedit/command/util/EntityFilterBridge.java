// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.command.util;

import com.sk89q.worldedit.entity.metadata.EntityProperties;
import dev.rustfabric.worldedit.EntityFilters;

/** Bind Rust's ordered selection masks to live, potentially side-effecting entity facets. */
public final class EntityFilterBridge {
    private EntityFilterBridge() {}

    // Commands receive a ready plan directly from Rust. Only plugins that construct their
    // own filters need this table, once for all ten types and all possible flag combinations.
    private static final class Plans {
        static final int TYPES = 10;
        static final int[] VALUES = new int[TYPES + 256];

        static {
            if (EntityFilters.plans(VALUES) != 0) throw new IllegalStateException("Incompatible entity filter table");
        }
    }

    static int removal(int type) { return Plans.VALUES[type]; }
    static int butcher(int flags) { return Plans.VALUES[Plans.TYPES + (flags & 255)]; }

    public static boolean matches(EntityProperties entity, int plan) {
        if (entity == null) return false;
        if (plan >= 0) {
            for (int types = plan; types != 0; types &= types - 1) {
                if (EntityRemover.Type.testFacet(Integer.numberOfTrailingZeros(types), entity)) return true;
            }
            return false;
        }
        for (int tests = ~plan; tests != 0; tests &= tests - 1) {
            boolean rejected = switch (Integer.numberOfTrailingZeros(tests)) {
                case 0 -> entity.isPlayerDerived();
                case 1 -> !entity.isLiving();
                case 2 -> entity.isAnimal();
                case 3 -> entity.isTamed();
                case 4 -> entity.isGolem();
                case 5 -> entity.isNPC();
                case 6 -> entity.isAmbient();
                case 7 -> entity.isTagged();
                case 8 -> entity.isArmorStand();
                case 9 -> entity.isWaterCreature();
                default -> throw new IllegalArgumentException("Invalid entity filter");
            };
            if (rejected) return false;
        }
        return true;
    }
}
