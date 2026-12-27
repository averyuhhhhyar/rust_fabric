// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import dev.rustfabric.worldedit.PlacementValues;

public record Placement(PlacementType placementType, BlockVector3 offset) {
    public BlockVector3 getPlacementPosition(RegionSelector selector, Actor actor) throws IncompleteRegionException {
        BlockVector3 base = placementType.getPlacementPosition(selector, actor);
        return (BlockVector3) PlacementValues.shift(base.x(), base.y(), base.z(), offset.x(), offset.y(), offset.z());
    }

    public boolean canBeUsedBy(Actor actor) {
        return placementType.canBeUsedBy(actor);
    }

    public Component getInfo() {
        if (offset.equals(BlockVector3.ZERO)) return TranslatableComponent.of(placementType.getTranslationKey());
        return TranslatableComponent.of(placementType.getTranslationKeyWithOffset(),
            TextComponent.of(offset.x()), TextComponent.of(offset.y()), TextComponent.of(offset.z()));
    }
}
