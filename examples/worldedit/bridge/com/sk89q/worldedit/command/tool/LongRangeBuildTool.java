// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.function.pattern.Pattern;

public class LongRangeBuildTool extends BrushTool implements DoubleActionTraceTool {
    private final Pattern primary;
    private final Pattern secondary;

    public LongRangeBuildTool(Pattern primary, Pattern secondary) {
        super("worldedit.tool.lrbuild");
        this.primary = primary;
        this.secondary = secondary;
    }

    @Override public boolean canUse(Actor actor) { return actor.hasPermission("worldedit.tool.lrbuild"); }

    @Override public boolean actPrimary(Platform platform, LocalConfiguration config,
            Player player, LocalSession session) {
        return place(player, session, primary);
    }

    @Override public boolean actSecondary(Platform platform, LocalConfiguration config,
            Player player, LocalSession session) {
        return place(player, session, secondary);
    }

    private boolean place(Player player, LocalSession session, Pattern pattern) {
        var target = traceTarget(player);
        if (target == null) return false;
        return ToolEdit.run(player, session, null, edit -> {
            var point = target.toVector().toBlockPoint();
            // Stock samples twice. A stateful pattern may change between
            // the air test at the hit and the actual placement.
            var sample = pattern.applyBlock(point);
            if (!sample.getBlockType().getMaterial().isAir()) {
                point = target.toVector().subtract(target.getDirection()).toBlockPoint();
            }
            edit.setBlock(point, pattern);
        });
    }
}
