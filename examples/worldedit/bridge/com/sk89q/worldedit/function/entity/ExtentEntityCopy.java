// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.function.entity;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.EntityFunction;
import com.sk89q.worldedit.internal.Constants;
import com.sk89q.worldedit.internal.helper.MCDirections;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.entity.EntityTypes;
import dev.rustfabric.worldedit.EntityValues;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;
import org.enginehub.linbus.tree.LinByteTag;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinIntArrayTag;
import org.enginehub.linbus.tree.LinIntTag;
import org.enginehub.linbus.tree.LinNumberTag;
import org.enginehub.linbus.tree.LinStringTag;
import org.enginehub.linbus.tree.LinTag;

/** Callback adapter for arbitrary extents and transforms. Command batches
 * use the detached Rust clipboard path and never allocate this adapter. */
public class ExtentEntityCopy implements EntityFunction {
    private final Vector3 from;
    private final Extent destination;
    private final Vector3 to;
    private final Transform transform;
    private boolean removing;

    public ExtentEntityCopy(Vector3 from, Extent destination, Vector3 to, Transform transform) {
        this.from = Objects.requireNonNull(from);
        this.destination = Objects.requireNonNull(destination);
        this.to = Objects.requireNonNull(to);
        this.transform = Objects.requireNonNull(transform);
    }

    public boolean isRemoving() { return removing; }
    public void setRemoving(boolean removing) { this.removing = removing; }

    @Override public boolean apply(Entity entity) throws WorldEditException {
        var state = entity.getState();
        if (state == null) return false;
        var location = entity.getLocation();
        var tag = state.getNbt();
        var tile = tag == null ? null : array(tag, "block_pos");
        if (tile == null && tag != null) tile = coordinates(tag, "Tile");
        boolean anchored = tile != null && (state.getType() == EntityTypes.PAINTING || location.toVector().equals(tile));
        if (anchored) location = location.setPosition(center(tile));
        var position = transform.apply(location.toVector().subtract(center(from.round())));
        if (anchored) position = position.subtract(0.5, 0.5, 0.5);
        var direction = transform.isIdentity() ? entity.getLocation().getDirection() : heading(location.getDirection());
        var target = new Location(destination, position.add(center(to.round())), direction);
        if (destination.createEntity(target, update(state)) == null) return false;
        if (isRemoving()) entity.remove();
        return true;
    }

    private static Vector3 center(Vector3 point) { return point.add(0.5, 0.5, 0.5); }

    private Vector3 heading(Vector3 direction) {
        return transform.apply(direction).subtract(transform.apply(Vector3.ZERO)).normalize();
    }

    private static Vector3 coordinates(LinCompoundTag tag, String prefix) {
        var values = tag.value();
        if (values.get(prefix + "X") instanceof LinNumberTag<?> x
                && values.get(prefix + "Y") instanceof LinNumberTag<?> y
                && values.get(prefix + "Z") instanceof LinNumberTag<?> z) {
            return Vector3.at(x.value().intValue(), y.value().intValue(), z.value().intValue());
        }
        return null;
    }

    private static Vector3 array(LinCompoundTag tag, String key) {
        if (!(tag.value().get(key) instanceof LinIntArrayTag ints)) return null;
        int[] a = ints.value();
        // A four-word leash is a UUID, not a coordinate.
        return a.length == 3 ? Vector3.at(a[0], a[1], a[2]) : null;
    }

    private BlockVector3 anchor(Vector3 point) {
        return transform.apply(point.subtract(from)).add(to).toBlockPoint();
    }

    private static LinIntArrayTag packed(BlockVector3 point) {
        return LinIntArrayTag.of(new int[] {point.x(), point.y(), point.z()});
    }

    private static void write(Map<String, LinTag<?>> fields, String prefix, BlockVector3 point) {
        fields.put(prefix + "X", LinIntTag.of(point.x()));
        fields.put(prefix + "Y", LinIntTag.of(point.y()));
        fields.put(prefix + "Z", LinIntTag.of(point.z()));
    }

    private BaseEntity update(BaseEntity state) {
        var tag = state.getNbt();
        if (tag == null) return state;
        var tile = coordinates(tag, "Tile");
        if (tile == null) tile = array(tag, "block_pos");
        var home = array(tag, "home_pos");
        var lead = array(tag, "leash");
        var legacy = tag.value().get("Leash") instanceof LinCompoundTag ? coordinates(tag, "") : null;
        if (tile == null && home == null && lead == null && legacy == null) return state;

        var fields = new LinkedHashMap<String, LinTag<?>>(tag.value());
        if (legacy != null && fields.get("Leash") instanceof LinCompoundTag leash) {
            var nested = new LinkedHashMap<String, LinTag<?>>(leash.value());
            write(nested, "", anchor(legacy));
            fields.put("Leash", LinCompoundTag.of(nested));
        }
        if (lead != null) fields.put("leash", packed(anchor(lead)));
        if (home != null) fields.put("home_pos", packed(anchor(home)));
        if (tile != null) {
            var point = anchor(tile);
            var platform = WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.WORLD_EDITING);
            if (platform.getDataVersion() < Constants.DATA_VERSION_MC_1_21_5) write(fields, "Tile", point);
            else fields.put("block_pos", packed(point));
            turnFrame(fields, state.getType() == EntityTypes.PAINTING);
        }
        return new BaseEntity(state.getType(), LazyReference.computed(LinCompoundTag.of(fields)));
    }

    private void turnFrame(Map<String, LinTag<?>> fields, boolean painting) {
        String key = fields.get("Facing") instanceof LinNumberTag<?> ? "Facing" : "facing";
        if (!(fields.get(key) instanceof LinNumberTag<?> number)) return;
        int value = number.value().intValue();
        var face = painting ? MCDirections.fromHorizontalHanging(value) : MCDirections.fromHanging(value);
        int flags = Direction.Flag.CARDINAL | (painting ? 0 : Direction.Flag.UPRIGHT);
        var next = Direction.findClosest(heading(face.toVector()), flags);
        int encoded = painting ? MCDirections.toHorizontalHanging(next) : MCDirections.toHanging(next);
        fields.put(key, LinByteTag.of((byte) encoded));
        if (painting || transform.isIdentity() || !(fields.get("ItemRotation") instanceof LinByteTag rotation)) return;
        boolean map = fields.get("Item") instanceof LinCompoundTag item
            && item.value().get("id") instanceof LinStringTag id && id.value().equals("minecraft:filled_map");
        double[] axis = new double[3];
        if (!EntityValues.axis(MCDirections.toHanging(face), rotation.value(), map, axis))
            throw new IllegalStateException("Invalid item frame direction");
        var target = transform.apply(Vector3.at(axis[0], axis[1], axis[2]));
        int steps = EntityValues.steps(encoded, map, target.x(), target.y(), target.z());
        fields.put("ItemRotation", LinByteTag.of((byte) steps));
    }
}
