// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.command.tool.brush.Brush;
import com.sk89q.worldedit.command.tool.brush.SphereBrush;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.MaskIntersection;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.util.Objects;

/** Bind a caller-owned brush and its trace and fill settings to one tool. */
public class BrushTool implements TraceTool {
    protected static int MAX_RANGE = 500;
    protected int range = -1;
    private String permission;
    private Brush brush;
    private Mask mask;
    private Mask traceMask;
    private Pattern material;
    private double size = 1;

    public BrushTool(String permission) { this(new SphereBrush(), permission); }
    public BrushTool(Brush brush, String permission) {
        this.brush = Objects.requireNonNull(brush);
        this.permission = Objects.requireNonNull(permission);
    }

    @Override public boolean canUse(Actor actor) { return actor.hasPermission(permission); }

    public Mask getMask() { return mask; }
    public void setMask(Mask mask) { this.mask = mask; }
    public Mask getTraceMask() { return traceMask; }
    public void setTraceMask(Mask mask) { traceMask = mask; }
    public Brush getBrush() { return brush; }
    public void setBrush(Brush brush, String permission) {
        this.brush = brush;
        this.permission = permission;
    }
    public Pattern getMaterial() { return material; }
    public void setFill(Pattern material) { this.material = material; }
    public double getSize() { return size; }
    public void setSize(double size) { this.size = size; }
    public int getRange() { return range < 0 ? MAX_RANGE : Math.min(range, MAX_RANGE); }
    public void setRange(int range) { this.range = range; }

    // The two long-range tools only fall back to the last block when the
    // caller explicitly set a range. Ordinary brushes always use it.
    final Location traceTarget(Player player) {
        var filter = getTraceMask();
        var target = range > -1 ? player.getBlockTrace(getRange(), true, filter)
            : player.getBlockTrace(MAX_RANGE, false, filter);
        if (target == null) player.printError(TranslatableComponent.of("worldedit.tool.no-block"));
        return target;
    }

    @Override public boolean actPrimary(Platform platform, LocalConfiguration config, Player player, LocalSession session) {
        var target = player.getBlockTrace(getRange(), true, traceMask);
        if (target == null) {
            player.printError(TranslatableComponent.of("worldedit.tool.no-block"));
            return true;
        }
        var bag = session.getBlockBag(player);
        try (var edit = session.createEditSession(player)) {
            if (mask != null) {
                var global = edit.getMask();
                if (global == null) edit.setMask(mask);
                else if (global instanceof MaskIntersection intersection) intersection.add(mask);
                else edit.setMask(new MaskIntersection(global, mask));
            }
            try {
                brush.build(edit, target.toVector().toBlockPoint(), material, size);
            } catch (MaxChangedBlocksException limit) {
                player.printError(TranslatableComponent.of("worldedit.tool.max-block-changes"));
            } finally {
                session.remember(edit);
            }
        } finally {
            if (bag != null) bag.flushChanges();
        }
        return true;
    }
}
