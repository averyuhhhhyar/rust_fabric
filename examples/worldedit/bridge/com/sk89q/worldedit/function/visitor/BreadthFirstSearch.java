// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.visitor;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import dev.rustfabric.worldedit.FloodTraversal;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.List;
import java.util.Objects;

/**
 * Adapter for caller-owned operations. A callback can add seeds, retain a
 * position by identity, mutate its directions or throw and resume later.
 * Keep those objects in the JVM. Rust supplies the command's axis order once.
 */
public abstract class BreadthFirstSearch implements Operation {
    private final RegionFunction action;
    private final ArrayDeque<BlockVector3> pending = new ArrayDeque<>();
    private final HashSet<BlockVector3> seen = new HashSet<>();
    private final List<BlockVector3> directions = new ArrayList<>();

    private int affected;

    private static final class Axes {
        private static final List<BlockVector3> AXES = read();

        private static List<BlockVector3> read() {
            var units = List.of(BlockVector3.UNIT_X, BlockVector3.UNIT_MINUS_X,
                    BlockVector3.UNIT_Y, BlockVector3.UNIT_MINUS_Y,
                    BlockVector3.UNIT_Z, BlockVector3.UNIT_MINUS_Z);
            int[] offsets = new int[11 * 3];
            if (!FloodTraversal.axes(offsets)) throw new IllegalStateException("Invalid flood axes");
            var result = new ArrayList<BlockVector3>(11);
            for (int i = 0; i < offsets.length; i += 3) {
                var unit = BlockVector3.at(offsets[i], offsets[i + 1], offsets[i + 2]);
                result.add(units.get(units.indexOf(unit)));
            }
            return List.copyOf(result);
        }
    }

    @SuppressWarnings("this-escape")
    protected BreadthFirstSearch(RegionFunction function) {
        action = Objects.requireNonNull(function);
        addAxes();
    }

    protected Collection<BlockVector3> getDirections() { return directions; }

    protected void addAxes() { directions.addAll(Axes.AXES.subList(0, 6)); }

    static void nonRising(Collection<BlockVector3> active) {
        active.clear();
        for (var unit : Axes.AXES.subList(6, 11)) active.add(unit);
    }

    protected void addDiagonal() {
        for (var direction : List.of(Direction.NORTHEAST, Direction.SOUTHEAST,
                Direction.SOUTHWEST, Direction.NORTHWEST)) {
            directions.add(direction.toBlockVector());
        }
    }

    public void visit(BlockVector3 position) {
        if (seen.add(Objects.requireNonNull(position))) pending.addLast(position);
    }

    protected abstract boolean isVisitable(BlockVector3 from, BlockVector3 to);

    public int getAffected() { return affected; }

    @Override public Operation resume(RunContext run) throws WorldEditException {
        while (!pending.isEmpty()) {
            var current = pending.removeFirst();
            if (action.apply(current)) affected++;
            for (var direction : directions) {
                var next = current.add(direction);
                // The mask can call visit() recursively, even on a rejected cell.
                if (seen.add(next) && isVisitable(current, next)) pending.addLast(next);
            }
        }
        return null;
    }

    @Override public void cancel() {}

    @Override public Iterable<Component> getStatusMessages() {
        return List.of(TranslatableComponent.of("worldedit.operation.affected.block",
                TextComponent.of(getAffected())).color(TextColor.LIGHT_PURPLE));
    }
}
