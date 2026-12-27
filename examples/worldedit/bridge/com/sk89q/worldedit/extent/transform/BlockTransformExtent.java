// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.transform;

import com.google.common.collect.Sets;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.AffineTransform;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.registry.state.BooleanProperty;
import com.sk89q.worldedit.registry.state.DirectionalProperty;
import com.sk89q.worldedit.registry.state.EnumProperty;
import com.sk89q.worldedit.registry.state.IntegerProperty;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.BlockTransforms;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Objects;
import java.util.Set;

/** Transform block states without changing their positions. Clipboard operations use Rust palette remapping directly. */
public class BlockTransformExtent extends AbstractDelegateExtent {
    private static final Direction[] DIRECTIONS = Direction.values();
    private static final Set<String> SIDES = Sets.newHashSet("north", "south", "east", "west");

    private final Transform transform;

    public BlockTransformExtent(Extent extent, Transform transform) {
        super(extent);
        this.transform = Objects.requireNonNull(transform);
    }

    public Transform getTransform() { return transform; }

    @Override public BlockState getBlock(BlockVector3 position) {
        return transform(super.getBlock(position), transform);
    }

    @Override public BaseBlock getFullBlock(BlockVector3 position) {
        return transform(super.getFullBlock(position), transform);
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 position, B block)
            throws WorldEditException {
        return super.setBlock(position, transform(block, transform.inverse()));
    }

    /** Return a transformed state of the same kind, preserving the holder's NBT and identity rules. */
    public static <B extends BlockStateHolder<B>> B transform(B block, Transform transform) {
        Objects.requireNonNull(block);
        if (Objects.requireNonNull(transform).isIdentity()) return block;
        List<? extends Property<?>> properties = block.getBlockType().getProperties();
        if (properties.isEmpty()) return block;
        var projection = transform instanceof AffineTransform affine ? new Projection(affine, properties) : null;
        B result = block;
        int domain = 0;
        for (var property : properties) {
            if (property instanceof DirectionalProperty facing) {
                var old = result.getState(facing);
                if (old != null) {
                    var value = projection == null
                        ? select(transform, old, facing.values(), Direction.Flag.ALL)
                        : projection.facing(domain, old);
                    if (value != null) result = result.with(facing, value);
                }
                ++domain;
            } else if (property instanceof EnumProperty prop) {
                if (prop.name().equals("axis")) {
                    var axis = axis(transform, projection, result.getState(prop));
                    if (axis != null) result = result.with(prop, axis);
                } else if (projection != null) {
                    result = projection.enumeration(result, prop);
                }
            } else if (property instanceof IntegerProperty prop
                    && prop.name().equals("rotation") && prop.values().size() == 16) {
                int rotation = result.getState(prop);
                int value = projection == null ? rotate(transform, rotation) : projection.rotation(rotation);
                if (value >= 0) result = result.with(prop, value);
            }
        }
        return connections(block, result, properties, transform, projection);
    }

    private static Direction direction(int index) {
        return index < 0 ? null : DIRECTIONS[index];
    }

    private static Direction select(Transform transform, Direction direction, List<Direction> allowed, int flags) {
        var vector = transform.apply(direction.toVector());
        var origin = transform.apply(Vector3.ZERO);
        int[] domain = new int[allowed.size()];
        for (int i = 0; i < domain.length; ++i) domain[i] = allowed.get(i).ordinal();
        int id = BlockTransforms.closest(new double[]{
            vector.x(), vector.y(), vector.z(), origin.x(), origin.y(), origin.z()
        }, domain);
        return id < 0 ? null : Direction.findClosest(direction(id).toVector(), flags);
    }

    private static String axis(Transform transform, Projection projection, String value) {
        Direction original = switch (value) {
            case "x" -> Direction.EAST;
            case "y" -> Direction.UP;
            case "z" -> Direction.NORTH;
            default -> null;
        };
        if (original == null) return null;
        int flags = Direction.Flag.UPRIGHT | Direction.Flag.CARDINAL;
        Direction axis = projection == null ? select(transform, original, Direction.valuesOf(flags), flags)
            : projection.axis(value);
        return switch (axis) {
            case EAST, WEST -> "x";
            case NORTH, SOUTH -> "z";
            case UP, DOWN -> "y";
            case null, default -> null;
        };
    }

    private static int rotate(Transform transform, int rotation) {
        var original = Direction.fromRotationIndex(rotation);
        if (original.isEmpty()) return -1;
        int flags = Direction.Flag.CARDINAL | Direction.Flag.ORDINAL | Direction.Flag.SECONDARY_ORDINAL;
        var value = select(transform, original.get(), Direction.valuesOf(flags), flags);
        return value == null ? -1 : value.toRotationIndex().orElse(-1);
    }

    private static <B extends BlockStateHolder<B>> B connections(
            B block, B result, List<? extends Property<?>> properties, Transform transform, Projection projection) {
        HashMap<String, Object> pending = null;
        for (var prop : properties) {
            String name = prop.name();
            if (!SIDES.contains(name)) continue;
            Object state = result.getState(prop);
            if (!(prop instanceof BooleanProperty && (Boolean) state)
                    && !(prop instanceof EnumProperty && !state.toString().equals("none"))) continue;
            Direction side = Direction.valueOf(name.toUpperCase(Locale.ROOT));
            Direction mapped = projection == null ? Direction.findClosest(transform.apply(side.toVector()), Direction.Flag.CARDINAL)
                : projection.cardinal(side);
            if (mapped == null) continue;
            if (prop instanceof BooleanProperty flag) result = result.with(flag, false);
            else if (prop instanceof EnumProperty text && text.values().contains("none")) result = result.with(text, "none");
            if (pending == null) pending = new HashMap<>();
            pending.put(mapped.name().toLowerCase(Locale.ROOT), state);
        }
        if (pending != null) {
            for (String name : SIDES) {
                Property<Object> side = block.getBlockType().getProperty(name);
                result = result.with(side, pending.get(name));
            }
        }
        return result;
    }

    /** One Rust projection for all live domains of this block. No registry references survive the call. */
    private static final class Projection {
        // See compat/block_transform.rs. Ordinals are in WorldEdit's public enum order.
        private static final int FACE = 4, AXIS = 10, ROTATION = 13, RESTRICTED = 29;
        private final int[] table;
        private final int flags;

        Projection(AffineTransform transform, List<? extends Property<?>> properties) {
            int count = 0;
            int words = 0;
            for (var prop : properties) {
                if (prop instanceof DirectionalProperty direction) {
                    ++count;
                    words = Math.addExact(words, Math.incrementExact(direction.values().size()));
                }
            }
            int[] domains = new int[words];
            int index = 0;
            for (var prop : properties) {
                if (prop instanceof DirectionalProperty direction) {
                    for (var allowed : direction.values()) domains[index++] = allowed.ordinal();
                    domains[index++] = -1;
                }
            }
            table = new int[Math.addExact(RESTRICTED, Math.multiplyExact(DIRECTIONS.length, count))];
            flags = BlockTransforms.project(transform.coefficients(), domains, table);
            if (flags < 0) throw new IllegalStateException("Inconsistent block direction domain");
        }

        private Direction facing(int domain, Direction input) {
            return direction(table[RESTRICTED + domain * DIRECTIONS.length + input.ordinal()]);
        }

        private Direction cardinal(Direction input) {
            return direction(table[input.ordinal()]);
        }

        private Direction axis(String axis) {
            return direction(table[AXIS + "xyz".indexOf(axis)]);
        }

        private int rotation(int index) {
            return index >= 0 && index < 16 ? table[ROTATION + index] : -1;
        }

        private <B extends BlockStateHolder<B>> B enumeration(B block, EnumProperty prop) {
            boolean horizontal = (flags & 2) != 0;
            boolean vertical = (flags & 4) != 0;
            return switch (prop.name()) {
                case "type" -> {
                    if (horizontal) block = flip(block, prop, "left", "right");
                    yield vertical ? flip(block, prop, "top", "bottom") : block;
                }
                case "half" -> vertical ? flip(block, prop, "top", "bottom") : block;
                case "orientation" -> {
                    String[] parts = block.getState(prop).split("_", 2);
                    Direction front = face(parts[0]);
                    Direction top = face(parts[1]);
                    String value = lower(front) + "_" + lower(top == Direction.DOWN ? Direction.UP : top);
                    yield prop.values().contains(value) ? block.with(prop, value) : block;
                }
                case "shape" -> {
                    if (horizontal) {
                        block = flip(block, prop, "outer_left", "outer_right");
                        block = flip(block, prop, "inner_left", "inner_right");
                    }
                    if (!rail(prop)) yield block;
                    if (vertical) {
                        block = flip(block, prop, "ascending_north", "ascending_south");
                        block = flip(block, prop, "ascending_east", "ascending_west");
                    }
                    String[] parts = block.getState(prop).split("_", 2);
                    String first = parts[0].equals("ascending") ? "ascending" : lower(cardinal(parse(parts[0])));
                    String second = lower(cardinal(parse(parts[1])));
                    String value = first + "_" + second;
                    if (!prop.values().contains(value)) value = second + "_" + first;
                    yield prop.values().contains(value) ? block.with(prop, value) : block;
                }
                default -> block;
            };
        }

        private static boolean rail(EnumProperty prop) {
            if (!com.sk89q.worldedit.WorldEdit.getInstance().getPlatformManager().isInitialized()) return false;
            var detector = BlockTypes.DETECTOR_RAIL;
            if (detector == null) return false;
            var shape = detector.getPropertyMap().get("shape");
            return shape != null && !shape.values().isEmpty() && prop.values().containsAll(shape.values());
        }

        private static <B extends BlockStateHolder<B>> B flip(B block, EnumProperty prop, String a, String b) {
            String value = block.getState(prop);
            String swapped = a.equals(value) ? b : b.equals(value) ? a : null;
            return swapped != null && prop.values().contains(swapped) ? block.with(prop, swapped) : block;
        }

        private static Direction parse(String value) {
            return Direction.valueOf(value.toUpperCase(Locale.ROOT));
        }

        private Direction face(String name) {
            return direction(table[FACE + parse(name).ordinal()]);
        }

        private static String lower(Direction direction) {
            return direction.toString().toLowerCase(Locale.ROOT);
        }
    }
}
