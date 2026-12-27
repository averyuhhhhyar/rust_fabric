// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.visitor;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.FlatRegionFunction;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.regions.FlatRegion;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import java.util.List;
import java.util.Objects;

public class FlatRegionVisitor implements Operation {
    private final FlatRegion region;
    private final FlatRegionFunction action;
    private int affected;

    public FlatRegionVisitor(FlatRegion region, FlatRegionFunction action) {
        this.region = Objects.requireNonNull(region);
        this.action = Objects.requireNonNull(action);
    }

    public int getAffected() { return affected; }

    @Override public Operation resume(RunContext run) throws WorldEditException {
        // Iterate the caller's live view. An exception leaves preceding successes visible.
        for (var column : region.asFlatRegion()) {
            if (action.apply(column)) affected++;
        }
        return null;
    }

    @Override public void cancel() {}

    @Override public Iterable<Component> getStatusMessages() {
        return List.of(TranslatableComponent.of("worldedit.operation.affected.column",
            TextComponent.of(getAffected())).color(TextColor.LIGHT_PURPLE));
    }
}
