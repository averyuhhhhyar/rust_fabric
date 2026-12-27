// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.extent.TracingExtent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.collection.BlockMap;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Objects;

/** Keep the trace in the same order as the real delegate chain, from world to caller. */
final class EditTrace {
    private final Actor actor;
    final List<TracingExtent> layers = new ArrayList<>();

    EditTrace(Actor actor) {
        this.actor = Objects.requireNonNull(actor, "An actor is required while tracing");
    }

    Extent wrap(Extent target) {
        var wrapper = new TracingExtent(target);
        layers.add(wrapper);
        return wrapper;
    }

    void report() {
        var active = layers.stream().filter(TracingExtent::isActive).toList();
        if (active.isEmpty()) {
            actor.printError(TranslatableComponent.of("worldedit.trace.no-tracing-extents"));
            return;
        }
        // Do not rebuild the union of visited locations for a successful edit.
        if (active.stream().allMatch(layer -> layer.getFailedActions().isEmpty())) return;
        // BlockMap preserves the same grouped position order as the command diagnostics.
        // A stack is a sequence of actual delegate identities, not just their types.
        var touched = Collections.newSetFromMap(BlockMap.<Boolean>create());
        for (var layer : active) touched.addAll(layer.getTouchedLocations());
        var witnesses = new HashMap<List<TracingExtent>, BlockVector3>();
        var stack = new ArrayList<TracingExtent>(active.size());
        for (var point : touched) {
            stack.clear();
            boolean failed = false;
            for (var layer : active) {
                if (layer.getTouchedLocations().contains(point)) {
                    stack.add(layer);
                    failed = failed || layer.getFailedActions().containsKey(point);
                }
            }
            if (failed && !witnesses.containsKey(stack)) witnesses.put(List.copyOf(stack), point);
        }
        witnesses.forEach((path, point) -> {
            var origin = path.getFirst();
            actor.printDebug(TranslatableComponent.of("worldedit.trace.action-failed",
                TextComponent.of(origin.getFailedActions().get(point).toString()),
                TextComponent.of(point.toString()),
                TextComponent.of(origin.getExtent().getClass().getName())));
        });
    }
}
