// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.visitor;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import java.util.List;

public class RegionVisitor implements Operation {
    private final Region region;
    private final RegionFunction action;
    private int affected;

    public RegionVisitor(Region region, RegionFunction function) {
        this.region = region;
        action = function;
    }

    public int getAffected() { return affected; }

    @Override public Operation resume(RunContext run) throws WorldEditException {
        for (var point : region) {
            if (action.apply(point)) affected++;
        }
        return null;
    }

    @Override public void cancel() {}

    @Override public Iterable<Component> getStatusMessages() {
        return List.of(TranslatableComponent.of("worldedit.operation.affected.block",
            TextComponent.of(getAffected())).color(TextColor.LIGHT_PURPLE));
    }
}
