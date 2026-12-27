// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.BlockNbtComponent.LocalPos;
import com.sk89q.worldedit.util.formatting.text.BlockNbtComponent.Pos;
import com.sk89q.worldedit.util.formatting.text.BlockNbtComponent.WorldPos;
import com.sk89q.worldedit.util.formatting.text.BlockNbtComponent.WorldPos.Coordinate;
import dev.rustfabric.worldedit.adventure.text.BlockNBTComponent;
import java.util.Objects;

final class Positions {
    private Positions() {}

    record Local(double left, double up, double forwards) implements LocalPos {
        @Override public String toString() { return String.format("^%f ^%f ^%f", left, up, forwards); }
    }

    record World(Coordinate x, Coordinate y, Coordinate z) implements WorldPos {
        World {
            Objects.requireNonNull(x);
            Objects.requireNonNull(y);
            Objects.requireNonNull(z);
        }
        @Override public String toString() { return x + " " + y + " " + z; }
    }

    record Axis(int value, Type type) implements Coordinate {
        Axis { Objects.requireNonNull(type); }
        @Override public String toString() { return (type == Type.RELATIVE ? "~" : "") + value; }
    }

    static BlockNBTComponent.Pos convert(Pos value) {
        if (value instanceof LocalPos local) {
            return BlockNBTComponent.LocalPos.localPos(local.left(), local.up(), local.forwards());
        }
        var world = (WorldPos) value;
        return BlockNBTComponent.WorldPos.worldPos(convert(world.x()), convert(world.y()), convert(world.z()));
    }

    private static BlockNBTComponent.WorldPos.Coordinate convert(Coordinate value) {
        return value.type() == Coordinate.Type.RELATIVE
            ? BlockNBTComponent.WorldPos.Coordinate.relative(value.value())
            : BlockNBTComponent.WorldPos.Coordinate.absolute(value.value());
    }

    static Pos convert(BlockNBTComponent.Pos value) {
        if (value instanceof BlockNBTComponent.LocalPos local) {
            return LocalPos.of(local.left(), local.up(), local.forwards());
        }
        var world = (BlockNBTComponent.WorldPos) value;
        return WorldPos.of(convert(world.x()), convert(world.y()), convert(world.z()));
    }

    private static Coordinate convert(BlockNBTComponent.WorldPos.Coordinate value) {
        return Coordinate.of(value.value(), Coordinate.Type.valueOf(value.type().name()));
    }
}
