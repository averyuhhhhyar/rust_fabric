// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.regions.polyhedron.Triangle;
import dev.rustfabric.worldedit.HullPlanes;
import java.util.ArrayList;
import java.util.List;

/** One Rust call per hull query. Cache only immutable plane coefficients,
 * and only while every observable triangle identity remains unchanged. */
final class HullFaces {
    private final Triangle[] entries;
    private final int active;
    private final double[] planes;
    private int hint;

    private HullFaces(Triangle[] entries, int active, int hint) {
        this.entries = entries;
        this.active = active;
        this.hint = hint;
        planes = new double[Math.multiplyExact(4, entries.length)];
        if (!HullPlanes.prepare(pack(entries), planes)) throw new IllegalStateException("Invalid hull plane frame");
    }

    static HullFaces create(List<Triangle> faces, Triangle last) {
        if (last != null && last.getClass() != Triangle.class) return null;
        int hint = -1;
        for (int i = 0; i < faces.size(); i++) {
            var face = faces.get(i);
            if (face == null || face.getClass() != Triangle.class) return null;
            if (face == last) hint = i;
        }
        // The fourth point can remove the very triangle that rejected it.
        // Until a new rejection, test that obsolete plane first.
        boolean stale = hint < 0 && last != null;
        var entries = faces.toArray(new Triangle[faces.size() + (stale ? 1 : 0)]);
        if (stale) {
            hint = faces.size();
            entries[hint] = last;
        }
        return new HullFaces(entries, faces.size(), hint);
    }

    boolean matches(List<Triangle> faces) {
        if (faces.size() != active) return false;
        for (int i = 0; i < active; i++) if (faces.get(i) != entries[i]) return false;
        return true;
    }

    Triangle rejection(Vector3 point) {
        int index = HullPlanes.reject(planes, active, hint, point.x(), point.y(), point.z());
        if (index == -1) return null;
        if (index < 0 || index >= entries.length) throw new IllegalStateException("Invalid rejecting face index");
        hint = index;
        return entries[index];
    }

    private static double[] pack(Triangle[] faces) {
        double[] points = new double[Math.multiplyExact(9, faces.length)];
        int i = 0;
        for (var face : faces) {
            for (int j = 0; j < 3; j++) {
                var point = face.getVertex(j);
                points[i++] = point.x();
                points[i++] = point.y();
                points[i++] = point.z();
            }
        }
        return points;
    }

    /** Update the original list in place. Keep the objects for surviving
     * triangles, including tags and references shared by cloned regions. */
    static boolean insert(ArrayList<Triangle> faces, Vector3 vertex) {
        for (var face : faces) if (face == null || face.getClass() != Triangle.class) return false;
        var before = faces.toArray(Triangle[]::new);
        int n = before.length;
        int[] changes = new int[Math.multiplyExact(4, n)];
        int added = HullPlanes.horizon(pack(before), changes, vertex.x(), vertex.y(), vertex.z());
        if (added < 0 || added > 3 * n) throw new IllegalStateException("Invalid hull horizon");
        var next = new ArrayList<Triangle>(n);
        for (int i = 0; i < n; i++) if (changes[i] == 0) next.add(before[i]);
        for (int i = 0; i < added; i++) {
            int edge = changes[n + i];
            if (edge < 0 || edge >= 3 * n) throw new IllegalStateException("Invalid horizon edge");
            next.add(before[edge / 3].getEdge(edge % 3).createTriangle(vertex));
        }
        if (next.size() != n || added != 0) {
            faces.clear();
            faces.addAll(next);
        }
        return true;
    }
}
