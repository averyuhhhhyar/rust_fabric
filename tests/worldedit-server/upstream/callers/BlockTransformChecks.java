// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.extent.transform.BlockTransformExtent;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.AffineTransform;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.registry.state.BooleanProperty;
import com.sk89q.worldedit.registry.state.DirectionalProperty;
import com.sk89q.worldedit.registry.state.EnumProperty;
import com.sk89q.worldedit.registry.state.IntegerProperty;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.IntStream;

/** Compare live WorldEdit state objects using a local property registry. */
public final class BlockTransformChecks {
    private BlockTransformChecks() {}

    private static BlockType type(String id, Property<?>... properties) {
        var registry = new LinkedHashMap<String, Property<?>>();
        for (var property : properties) registry.put(property.name(), property);
        return new BlockType(id.contains(":") ? id : "worldedit:" + id) {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return registry; }
        };
    }

    private static void check(String label, BlockState block, Transform transform) {
        String before = block.getAsString();
        BlockState result = BlockTransformExtent.transform(block, transform);
        if (!before.equals(block.getAsString()) || result.getBlockType() != block.getBlockType()) {
            throw new AssertionError(label);
        }
        System.out.println("RF_RESULT " + label + " " + result.getAsString() + " " + (result == block));
    }

    public static void main(String[] args) {
        var id = new AffineTransform();
        var turn = id.rotateY(-90);
        var mirror = id.scale(-1, -1, 1);
        var facing = new DirectionalProperty("facing",
            List.of(Direction.NORTH, Direction.WEST, Direction.SOUTH, Direction.EAST));
        var state = type("steps", facing,
            new EnumProperty("half", List.of("bottom", "top"))).getDefaultState();
        check("identity", state, id);
        check("rotation", state, turn);
        check("translation", state, turn.translate(300, -17, -29));
        check("mirror", state, mirror);
        check("zero", state, id.scale(0));
        check("restricted_tie", state, id.rotateX(90));
        check("empty", type("empty").getDefaultState(), turn);
        check("axis", type("log", new EnumProperty("axis", List.of("x", "y", "z"))).getDefaultState(), turn);
        check("chest", type("chest", new EnumProperty("type", List.of("right", "single", "left"))).getDefaultState(), mirror);
        check("slab", type("slab", new EnumProperty("type", List.of("top", "bottom", "double"))).getDefaultState(), mirror);
        check("absent", type("fixed", new EnumProperty("half", List.of("top"))).getDefaultState(), mirror);
        check("crafter", type("crafter", new EnumProperty("orientation", List.of("north_up", "east_up", "west_up"))).getDefaultState(), turn);
        var rotation = new IntegerProperty("rotation", IntStream.range(0, 16).boxed().toList());
        for (var sign : type("sign", rotation).getAllStates()) {
            check("sign_" + sign.getState(rotation), sign, turn);
        }
        var north = new BooleanProperty("north", List.of(true, false));
        var wall = type("wall", north, new BooleanProperty("south", List.of(false, true)),
            new BooleanProperty("west", List.of(false, true)),
            new BooleanProperty("east", List.of(false, true)));
        check("wall", wall.getDefaultState(), turn);
        var rail = type("minecraft:detector_rail", new EnumProperty("shape", List.of(
            "north_south", "east_west", "ascending_north", "ascending_south", "ascending_east", "ascending_west")));
        BlockType.REGISTRY.register(rail.id(), rail);
        var instance = com.sk89q.worldedit.WorldEdit.getInstance();
        instance.getEventBus().post(new com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent());
        if (!instance.getPlatformManager().isInitialized()) throw new AssertionError("no platform event");
        for (var track : rail.getAllStates()) {
            check("track_turn", track, turn);
            check("track_flip", track, mirror);
        }
        check("stairs", type("stairs", new EnumProperty("shape", List.of("inner_left", "inner_right"))).getDefaultState(), mirror);
        StringBuilder callbacks = new StringBuilder();
        check("callback", state, new Transform() {
            @Override public boolean isIdentity() { callbacks.append("identity "); return false; }
            @Override public Vector3 apply(Vector3 input) {
                callbacks.append(input.x()).append('/').append(input.y()).append('/').append(input.z()).append(' ');
                return Vector3.at(17 - input.z(), input.y(), input.x());
            }
            @Override public Transform combine(Transform other) { throw new AssertionError(); }
            @Override public Transform inverse() { throw new AssertionError(); }
        });
        System.out.println("RF_RESULT calls " + callbacks.toString().trim());
    }
}
