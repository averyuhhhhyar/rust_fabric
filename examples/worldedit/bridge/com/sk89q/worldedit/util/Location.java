// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.Vector3;
import dev.rustfabric.worldedit.LocationValues;
import java.util.Objects;

/** Immutable point and facing direction. The extent belongs to the caller. */
public class Location {
    private final Extent extent;
    private final Vector3 position;
    private final float yaw;
    private final float pitch;

    public Location(Extent extent) {
        this(extent, Vector3.ZERO);
    }

    public Location(Extent extent, double x, double y, double z) {
        this(extent, Vector3.at(x, y, z));
    }

    public Location(Extent extent, Vector3 position) {
        this(extent, position, 0f, 90f);
    }

    public Location(Extent extent, double x, double y, double z, Vector3 direction) {
        this(extent, Vector3.at(x, y, z), direction);
    }

    public Location(Extent extent, double x, double y, double z, float yaw, float pitch) {
        this(extent, Vector3.at(x, y, z), yaw, pitch);
    }

    public Location(Extent extent, Vector3 position, Vector3 direction) {
        this(extent, position, LocationValues.angles(direction.x(), direction.y(), direction.z()));
    }

    private Location(Extent extent, Vector3 position, long angles) {
        this(extent, position, Float.intBitsToFloat((int) (angles >>> 32)), Float.intBitsToFloat((int) angles));
    }

    public Location(Extent extent, Vector3 position, float yaw, float pitch) {
        this.extent = Objects.requireNonNull(extent);
        this.position = Objects.requireNonNull(position);
        this.yaw = yaw;
        this.pitch = pitch;
    }

    public Extent getExtent() { return extent; }
    public Vector3 toVector() { return position; }
    public float getYaw() { return yaw; }
    public float getPitch() { return pitch; }
    public double getX() { return position.x(); }
    public double getY() { return position.y(); }
    public double getZ() { return position.z(); }
    public int getBlockX() { return position.blockX(); }
    public int getBlockY() { return position.blockY(); }
    public int getBlockZ() { return position.blockZ(); }

    public Location setExtent(Extent value) {
        // Changing extents round-trips through the direction in WorldEdit.
        return new Location(value, position, getDirection());
    }

    public Location setYaw(float value) { return new Location(extent, position, value, pitch); }
    public Location setPitch(float value) { return new Location(extent, position, yaw, value); }
    public Location setX(double x) { return new Location(extent, position.withX(x), yaw, pitch); }
    public Location setY(double y) { return new Location(extent, position.withY(y), yaw, pitch); }
    public Location setZ(double z) { return new Location(extent, position.withZ(z), yaw, pitch); }
    public Location setPosition(Vector3 value) { return new Location(extent, value, yaw, pitch); }

    public Location setDirection(float yaw, float pitch) {
        return new Location(extent, position, yaw, pitch);
    }

    public Location setDirection(Vector3 direction) {
        return new Location(extent, position, direction);
    }

    public Direction getDirectionEnum() {
        return Direction.findClosest(getDirection(), Direction.Flag.ALL);
    }

    public Vector3 getDirection() {
        if (Float.isNaN(getYaw()) && Float.isNaN(getPitch())) return Vector3.ZERO;
        // Keep the JVM's exact trig primitives. The projection is shared with Rust locations.
        double y = Math.toRadians(getYaw());
        double p = Math.toRadians(getPitch());
        return (Vector3) LocationValues.direction(Math.sin(y), Math.cos(y), Math.sin(p), Math.cos(p));
    }

    @Override
    public boolean equals(Object other) {
        if (this == other) return true;
        return other instanceof Location that
            && Float.compare(getPitch(), that.getPitch()) == 0
            && Float.compare(getYaw(), that.getYaw()) == 0
            && toVector().equals(that.toVector()) && getExtent().equals(that.getExtent());
    }

    @Override
    public int hashCode() {
        int value = 31 * getExtent().hashCode() + toVector().hashCode();
        value = 31 * value + Float.floatToIntBits(getPitch());
        return 31 * value + Float.floatToIntBits(getYaw());
    }

    @Override
    public String toString() {
        return "Location{extent=" + getExtent() + ",position=" + toVector()
            + ",pitch=" + getPitch() + ",yaw=" + getYaw() + "}";
    }
}
