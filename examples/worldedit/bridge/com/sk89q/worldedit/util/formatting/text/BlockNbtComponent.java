// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import java.util.function.Consumer;

public interface BlockNbtComponent extends NbtComponent<BlockNbtComponent, BlockNbtComponent.Builder>,
        ScopedComponent<BlockNbtComponent> {
    static Builder builder() { return new DynamicComponents.BlockNbtBuilder(); }

    static BlockNbtComponent of(String nbtPath, Pos pos) {
        return builder().nbtPath(nbtPath).pos(pos).build();
    }

    static BlockNbtComponent make(Consumer<? super Builder> edit) {
        var builder = builder();
        edit.accept(builder);
        return builder.build();
    }

    Pos pos();
    BlockNbtComponent pos(Pos pos);

    default BlockNbtComponent localPos(double left, double up, double forwards) {
        return pos(LocalPos.of(left, up, forwards));
    }

    default BlockNbtComponent worldPos(WorldPos.Coordinate x, WorldPos.Coordinate y, WorldPos.Coordinate z) {
        return pos(WorldPos.of(x, y, z));
    }

    default BlockNbtComponent absoluteWorldPos(int x, int y, int z) {
        return worldPos(WorldPos.Coordinate.absolute(x), WorldPos.Coordinate.absolute(y), WorldPos.Coordinate.absolute(z));
    }

    default BlockNbtComponent relativeWorldPos(int x, int y, int z) {
        return worldPos(WorldPos.Coordinate.relative(x), WorldPos.Coordinate.relative(y), WorldPos.Coordinate.relative(z));
    }

    interface Builder extends NbtComponentBuilder<BlockNbtComponent, Builder> {
        Builder pos(Pos pos);

        default Builder localPos(double left, double up, double forwards) {
            return pos(LocalPos.of(left, up, forwards));
        }

        default Builder worldPos(WorldPos.Coordinate x, WorldPos.Coordinate y, WorldPos.Coordinate z) {
            return pos(WorldPos.of(x, y, z));
        }

        default Builder absoluteWorldPos(int x, int y, int z) {
            return worldPos(WorldPos.Coordinate.absolute(x), WorldPos.Coordinate.absolute(y), WorldPos.Coordinate.absolute(z));
        }

        default Builder relativeWorldPos(int x, int y, int z) {
            return worldPos(WorldPos.Coordinate.relative(x), WorldPos.Coordinate.relative(y), WorldPos.Coordinate.relative(z));
        }
    }

    interface Pos {}

    interface LocalPos extends Pos {
        static LocalPos of(double left, double up, double forwards) {
            return new Positions.Local(left, up, forwards);
        }

        double left();
        double up();
        double forwards();
    }

    interface WorldPos extends Pos {
        static WorldPos of(Coordinate x, Coordinate y, Coordinate z) { return new Positions.World(x, y, z); }
        Coordinate x();
        Coordinate y();
        Coordinate z();

        interface Coordinate {
            static Coordinate absolute(int value) { return of(value, Type.ABSOLUTE); }
            static Coordinate relative(int value) { return of(value, Type.RELATIVE); }
            static Coordinate of(int value, Type type) { return new Positions.Axis(value, type); }
            int value();
            Type type();

            enum Type { ABSOLUTE, RELATIVE }
        }
    }

}
