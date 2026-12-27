// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Locatable;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.RegionSelector;
import java.util.Objects;

/** Read just the live anchor required by this mode. */
public enum PlacementType {
    WORLD {
        public BlockVector3 getPlacementPosition(RegionSelector selector, Actor actor) {
            return BlockVector3.ZERO;
        }
    },
    PLAYER {
        public BlockVector3 getPlacementPosition(RegionSelector selector, Actor actor) throws IncompleteRegionException {
            if (!canBeUsedBy(actor)) throw new IncompleteRegionException();
            Locatable player = (Locatable) actor;
            return player.getBlockLocation().toVector().toBlockPoint();
        }
    },
    HERE {
        public BlockVector3 getPlacementPosition(RegionSelector selector, Actor actor) {
            throw unresolved();
        }
    },
    POS1 {
        public BlockVector3 getPlacementPosition(RegionSelector selector, Actor actor) throws IncompleteRegionException {
            return selector.getPrimaryPosition();
        }
    },
    MIN {
        public BlockVector3 getPlacementPosition(RegionSelector selector, Actor actor) throws IncompleteRegionException {
            return selector.getRegion().getMinimumPoint();
        }
    },
    MAX {
        public BlockVector3 getPlacementPosition(RegionSelector selector, Actor actor) throws IncompleteRegionException {
            return selector.getRegion().getMaximumPoint();
        }
    };

    private final String key = "worldedit.toggleplace." + name().toLowerCase(java.util.Locale.ROOT);

    private static IllegalStateException unresolved() {
        return new IllegalStateException("PlacementType.HERE cannot be used. Use PLAYER or WORLD instead.");
    }

    public abstract BlockVector3 getPlacementPosition(RegionSelector selector, Actor actor)
        throws IncompleteRegionException;

    public boolean canBeUsedBy(Actor actor) {
        return this != PLAYER && this != HERE || Objects.requireNonNull(actor) instanceof Locatable;
    }

    public String getTranslationKey() {
        if (this == HERE) throw unresolved();
        return key;
    }

    public String getTranslationKeyWithOffset() {
        return getTranslationKey() + "-offset";
    }
}
