// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.polyhedron;

import com.sk89q.worldedit.math.Vector3;
import java.util.Objects;

/** Undirected identity, directed triangle construction. */
public class Edge {
    private final Vector3 start;
    private final Vector3 end;

    public Edge(Vector3 start, Vector3 end) {
        this.start = Objects.requireNonNull(start);
        this.end = Objects.requireNonNull(end);
    }

    @Override public boolean equals(Object value) {
        return value instanceof Edge edge && ((start.equals(edge.start) && end.equals(edge.end))
            || (start.equals(edge.end) && end.equals(edge.start)));
    }

    @Override public int hashCode() { return start.hashCode() ^ end.hashCode(); }
    @Override public String toString() { return "(" + start + "," + end + ")"; }
    public Triangle createTriangle(Vector3 vertex) { return new Triangle(start, end, vertex); }
    public Triangle createTriangle2(Vector3 vertex) { return new Triangle(start, vertex, end); }
}
