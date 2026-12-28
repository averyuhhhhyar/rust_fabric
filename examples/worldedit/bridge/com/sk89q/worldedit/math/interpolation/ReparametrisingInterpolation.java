// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.interpolation;

import com.sk89q.worldedit.math.Vector3;
import java.util.List;
import java.util.Objects;
import java.util.TreeMap;

/** Map a distance to the caller's parameter space by probing its arcLength callback. */
public class ReparametrisingInterpolation implements Interpolation {
    private final TreeMap<Double, Double> parameters = new TreeMap<>();
    private final Interpolation base;
    private double length;

    public ReparametrisingInterpolation(Interpolation base) {
        this.base = Objects.requireNonNull(base);
    }

    public Interpolation getBaseInterpolation() { return base; }

    @Override public void setNodes(List<Node> nodes) {
        base.setNodes(Objects.requireNonNull(nodes));
        parameters.clear();
        parameters.put(0.0, 0.0);
        length = base.arcLength(0, 1);
        parameters.put(length, 1.0);
    }

    private double parameter(double t) {
        if (parameters.isEmpty()) throw new IllegalStateException("Must call setNodes first.");
        double target = Math.min(1, t) * length;
        var lower = parameters.floorEntry(target);
        if (lower.getKey() == target) return lower.getValue();
        var upper = parameters.ceilingEntry(target);
        if (upper == null) {
            System.getLogger(getClass().getName()).log(System.Logger.Level.WARNING,
                "Error in arcToParameter: no ceiling entry for " + target + " found!");
            return 0;
        }
        if (upper.getKey() == target) return upper.getValue();

        // A plugin may return non-monotone distances or replace a cached key.
        // Retain the active bracket independently and never speculate on calls.
        double left = lower.getValue(), right = upper.getValue();
        double low = lower.getKey(), high = upper.getKey();
        for (int probe = 1; ; ++probe) {
            double mid = (left + right) * 0.5;
            double distance = base.arcLength(0, mid);
            parameters.put(distance, mid);
            if (distance < low) return left;
            if (distance > high) return right;
            if (probe == 10 || Math.abs(distance - target) < 0.01) return mid;
            if (target < distance) {
                high = distance;
                right = mid;
            } else {
                low = distance;
                left = mid;
            }
        }
    }

    @Override public Vector3 getPosition(double t) {
        return t > 1 ? null : base.getPosition(parameter(t));
    }

    @Override public Vector3 get1stDerivative(double t) {
        return t > 1 ? null : base.get1stDerivative(parameter(t)).normalize().multiply(length);
    }

    @Override public int getSegment(double t) {
        return t > 1 ? Integer.MAX_VALUE : base.getSegment(parameter(t));
    }

    @Override public double arcLength(double a, double b) {
        return base.arcLength(parameter(a), parameter(b));
    }
}
