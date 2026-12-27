// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.regions.polyhedron.Edge;
import com.sk89q.worldedit.regions.polyhedron.Triangle;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;
import dev.rustfabric.worldedit.HullPlanes;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashSet;
import java.util.Objects;

public class ConvexPolyhedralRegion extends AbstractRegion {
    private final LinkedHashSet<BlockVector3> vertices = new LinkedHashSet<>();
    private final LinkedHashSet<BlockVector3> deferred = new LinkedHashSet<>();
    private final ArrayList<Triangle> faces = new ArrayList<>();
    private BlockVector3 min;
    private BlockVector3 max;
    private BlockVector3 sum = BlockVector3.ZERO;
    private Triangle last;
    private HullFaces planes;
    private boolean exposed;

    public ConvexPolyhedralRegion(World world) { super(world); }

    public ConvexPolyhedralRegion(ConvexPolyhedralRegion other) {
        this(other.world);
        vertices.addAll(other.vertices);
        deferred.addAll(other.deferred);
        faces.addAll(other.faces);
        min = other.min;
        max = other.max;
        sum = other.sum;
        last = other.last;
    }

    @Override public AbstractRegion clone() { return new ConvexPolyhedralRegion(this); }

    public void clear() {
        vertices.clear();
        deferred.clear();
        faces.clear();
        min = max = null;
        sum = BlockVector3.ZERO;
        last = null;
        planes = null;
    }

    private void include(BlockVector3 point) {
        vertices.add(point);
        min = min == null ? point : min.getMinimum(point);
        max = max == null ? point : max.getMaximum(point);
        sum = sum.add(point);
    }

    public boolean addVertex(BlockVector3 vertex) {
        Objects.requireNonNull(vertex);
        last = null;
        planes = null;
        if (vertices.contains(vertex)) return false;
        var point = vertex.toVector3();
        if (vertices.size() == 3) {
            if (deferred.contains(vertex)) return false;
            if (inside(point)) return deferred.add(vertex);
        } else if (vertices.size() == 2) {
            var iter = vertices.iterator();
            var a = iter.next();
            var b = iter.next();
            int[] triple = {a.x(), a.y(), a.z(), b.x(), b.y(), b.z(), vertex.x(), vertex.y(), vertex.z()};
            if (HullPlanes.aligned(triple)) return deferred.add(vertex);
        }

        include(vertex);
        if (vertices.size() < 3) return true;
        planes = null;
        if (vertices.size() == 3) {
            var iter = vertices.iterator();
            var a = iter.next().toVector3();
            var b = iter.next().toVector3();
            faces.add(new Triangle(a, b, point));
            faces.add(new Triangle(a, point, b));
            return true;
        }
        if (!HullFaces.insert(faces, point)) insertWithCallbacks(point);
        if (!deferred.isEmpty()) {
            // Deferred collinear or coplanar vertices precede the new point
            // in the public vertex order. Its contribution to sum stays put.
            vertices.remove(vertex);
            var pending = new ArrayList<>(deferred);
            deferred.clear();
            for (var prior : pending) addVertex(prior);
            vertices.add(vertex);
        }
        return true;
    }

    private void insertWithCallbacks(Vector3 point) {
        // User-provided Triangle subclasses own their visibility and edges.
        var boundary = new LinkedHashSet<Edge>();
        var iter = faces.iterator();
        while (iter.hasNext()) {
            var face = iter.next();
            if (!face.above(point)) continue;
            iter.remove();
            for (int i = 0; i < 3; i++) {
                var edge = face.getEdge(i);
                if (!boundary.remove(edge)) boundary.add(edge);
            }
        }
        for (var edge : boundary) faces.add(edge.createTriangle(point));
    }

    public boolean isDefined() { return !faces.isEmpty(); }
    @Override public BlockVector3 getMinimumPoint() { return min; }
    @Override public BlockVector3 getMaximumPoint() { return max; }
    @Override public Vector3 getCenter() { return sum.toVector3().divide(vertices.size()); }

    @Override public void expand(BlockVector3... changes) throws RegionOperationException {
        throw new RegionOperationException(TranslatableComponent.of("worldedit.selection.convex.error.cannot-expand"));
    }

    @Override public void contract(BlockVector3... changes) throws RegionOperationException {
        throw new RegionOperationException(TranslatableComponent.of("worldedit.selection.convex.error.cannot-contract"));
    }

    private static void translate(Collection<BlockVector3> points, BlockVector3 delta) {
        var before = new ArrayList<>(points);
        points.clear();
        for (var point : before) points.add(delta.add(point));
    }

    @Override public void shift(BlockVector3 delta) {
        var move = delta.toVector3();
        translate(vertices, delta);
        translate(deferred, delta);
        planes = null;
        for (int i = 0; i < faces.size(); i++) {
            var face = faces.get(i);
            faces.set(i, new Triangle(move.add(face.getVertex(0)), move.add(face.getVertex(1)), move.add(face.getVertex(2))));
        }
        min = delta.add(min);
        max = delta.add(max);
        sum = delta.multiply(vertices.size()).add(sum);
        last = null;
    }

    @Override public boolean contains(BlockVector3 point) {
        return isDefined() && point.containedWithin(getMinimumPoint(), getMaximumPoint()) && inside(point.toVector3());
    }

    private boolean inside(Vector3 point) {
        if (planes == null || (exposed && !planes.matches(faces))) planes = HullFaces.create(faces, last);
        if (planes != null) {
            var rejection = planes.rejection(point);
            if (rejection == null) return true;
            last = rejection;
            return false;
        }
        if (last != null && last.above(point)) return false;
        for (var face : faces) {
            if (face != last && face.above(point)) {
                last = face;
                return false;
            }
        }
        return true;
    }

    public Collection<BlockVector3> getVertices() {
        if (deferred.isEmpty()) return vertices;
        var result = new ArrayList<>(vertices);
        result.addAll(deferred);
        return result;
    }

    public Collection<Triangle> getTriangles() {
        exposed = true;
        return faces;
    }

    void restore(int[] frame) {
        clear();
        int pos = 9;
        for (int i = 0; i < frame[5]; i++, pos += 3) include(CommandHull.point(frame, pos));
        for (int i = 0; i < frame[6]; i++, pos += 3) deferred.add(CommandHull.point(frame, pos));
        for (int i = 0; i < frame[7]; i++, pos += 9) faces.add(CommandHull.face(frame, pos));
        if (frame[8] == 1) last = CommandHull.face(frame, pos);
    }
}
