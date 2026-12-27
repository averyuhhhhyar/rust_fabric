// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform.permission;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import dev.rustfabric.worldedit.PlacementValues;
import java.util.Objects;
import java.util.Optional;

public class ActorSelectorLimits implements SelectorLimits {
    private final LocalConfiguration limits;
    private final Actor actor;

    public ActorSelectorLimits(LocalConfiguration limits, Actor actor) {
        this.limits = Objects.requireNonNull(limits);
        this.actor = Objects.requireNonNull(actor);
    }

    public static ActorSelectorLimits forActor(Actor actor) {
        return new ActorSelectorLimits(WorldEdit.getInstance().getConfiguration(), actor);
    }

    public Optional<Integer> getPolygonVertexLimit() {
        boolean bypass = actor.hasPermission(OverridePermissions.NO_LIMITS);
        return effective(bypass, limits.defaultMaxPolygonalPoints, limits.maxPolygonalPoints);
    }

    public Optional<Integer> getPolyhedronVertexLimit() {
        boolean bypass = actor.hasPermission(OverridePermissions.NO_LIMITS);
        return effective(bypass, limits.defaultMaxPolyhedronPoints, limits.maxPolyhedronPoints);
    }

    private static Optional<Integer> effective(boolean bypass, int preferred, int cap) {
        int size = PlacementValues.limit(bypass, preferred, cap);
        return size > 0 ? Optional.of(size) : Optional.empty();
    }
}
