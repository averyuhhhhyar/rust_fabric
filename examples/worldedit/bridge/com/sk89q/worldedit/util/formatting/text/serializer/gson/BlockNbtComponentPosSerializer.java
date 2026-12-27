// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.serializer.gson;

import com.google.gson.JsonDeserializationContext;
import com.google.gson.JsonDeserializer;
import com.google.gson.JsonElement;
import com.google.gson.JsonParseException;
import com.google.gson.JsonPrimitive;
import com.google.gson.JsonSerializationContext;
import com.google.gson.JsonSerializer;
import com.sk89q.worldedit.util.formatting.text.BlockNbtComponent;
import java.lang.reflect.Type;
import java.util.regex.Pattern;

public class BlockNbtComponentPosSerializer
        implements JsonDeserializer<BlockNbtComponent.Pos>, JsonSerializer<BlockNbtComponent.Pos> {
    public static final BlockNbtComponentPosSerializer INSTANCE = new BlockNbtComponentPosSerializer();

    @Override public BlockNbtComponent.Pos deserialize(JsonElement json, Type type, JsonDeserializationContext context) {
        return position(json.getAsString());
    }

    @Override public JsonElement serialize(BlockNbtComponent.Pos pos, Type type, JsonSerializationContext context) {
        return new JsonPrimitive(position(pos));
    }

    // WorldEdit permits signed builder positions but the pinned wire syntax accepts unsigned axes only.
    private static final Pattern WORLD = Pattern.compile("~?[0-9]+");
    private static final Pattern LOCAL = Pattern.compile("[0-9]+(?:[.][0-9]+)?");

    private static BlockNbtComponent.Pos position(String source) {
        String[] axes = source.split(" ", 4);
        if (axes.length == 3) {
            boolean local = source.startsWith("^");
            for (var axis : axes) {
                if (local ? !axis.startsWith("^") || !LOCAL.matcher(axis.substring(1)).matches()
                        : !WORLD.matcher(axis).matches()) {
                    throw badPosition(source);
                }
            }
            if (local) {
                return BlockNbtComponent.LocalPos.of(Double.parseDouble(axes[0].substring(1)),
                    Double.parseDouble(axes[1].substring(1)), Double.parseDouble(axes[2].substring(1)));
            }
            return BlockNbtComponent.WorldPos.of(coordinate(axes[0]), coordinate(axes[1]), coordinate(axes[2]));
        }
        throw badPosition(source);
    }

    private static JsonParseException badPosition(String source) {
        return new JsonParseException("Don't know how to turn " + source + " into a Position");
    }

    private static BlockNbtComponent.WorldPos.Coordinate coordinate(String axis) {
        return axis.startsWith("~")
            ? BlockNbtComponent.WorldPos.Coordinate.relative(Integer.parseInt(axis.substring(1)))
            : BlockNbtComponent.WorldPos.Coordinate.absolute(Integer.parseInt(axis));
    }

    private static String position(BlockNbtComponent.Pos pos) {
        if (pos instanceof BlockNbtComponent.LocalPos local) {
            return "^" + local.left() + " ^" + local.up() + " ^" + local.forwards();
        }
        var world = (BlockNbtComponent.WorldPos) pos;
        return axis(world.x()) + " " + axis(world.y()) + " " + axis(world.z());
    }

    private static String axis(BlockNbtComponent.WorldPos.Coordinate value) {
        return (value.type() == BlockNbtComponent.WorldPos.Coordinate.Type.RELATIVE ? "~" : "") + value.value();
    }
}
