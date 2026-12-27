// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.polyhedron;

import com.sk89q.worldedit.math.Vector3;
import dev.rustfabric.worldedit.HullPlanes;
import java.util.Objects;

public class Triangle {
    private final Vector3[] vertices;
    private String label = "Triangle";

    public Triangle(Vector3 a, Vector3 b, Vector3 c) {
        vertices = new Vector3[] {Objects.requireNonNull(a), Objects.requireNonNull(b), Objects.requireNonNull(c)};
    }

    public Vector3 getVertex(int index) { return vertices[index]; }

    public Edge getEdge(int index) {
        return new Edge(vertices[index], vertices[index == 2 ? 0 : index + 1]);
    }

    private int side(Vector3 point) {
        var a = vertices[0];
        var b = vertices[1];
        var c = vertices[2];
        double[] frame = {a.x(), a.y(), a.z(), b.x(), b.y(), b.z(), c.x(), c.y(), c.z()};
        return HullPlanes.side(frame, point.x(), point.y(), point.z());
    }

    public boolean below(Vector3 point) { return side(point) == -1; }
    public boolean above(Vector3 point) { return side(point) == 1; }

    public Triangle tag(String tag) {
        label = Objects.requireNonNull(tag);
        return this;
    }

    @Override public String toString() {
        return label + "(" + vertices[0] + "," + vertices[1] + "," + vertices[2] + ")";
    }
}
