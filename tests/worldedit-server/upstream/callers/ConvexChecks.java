// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.cui.CUIEvent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.regions.ConvexPolyhedralRegion;
import com.sk89q.worldedit.regions.polyhedron.Edge;
import com.sk89q.worldedit.regions.polyhedron.Triangle;
import com.sk89q.worldedit.regions.selector.ConvexPolyhedralRegionSelector;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.world.World;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Optional;

/** Compare ordered topology, cached planes and externally supplied triangle callbacks. */
public final class ConvexChecks {
    private static final BlockVector3 ORIGIN = BlockVector3.ZERO;
    private static final BlockVector3 EAST = BlockVector3.at(4, 0, 0);
    private static final BlockVector3 UP = BlockVector3.at(0, 4, 0);
    private static final BlockVector3 SOUTH = BlockVector3.at(0, 0, 4);
    private ConvexChecks() {}

    private static void triangles() {
        var a = Vector3.at(0.25, 0.25, 0.25);
        var b = Vector3.at(2.125, 0, 0.25);
        var c = Vector3.at(0, 1, 0.25);
        var t = new Triangle(a, b, c);
        assert t.above(Vector3.at(0, 0, 0.5)) && t.below(Vector3.ZERO);
        assert !t.above(c) && !t.below(c);
        var edge = t.getEdge(2);
        assert edge.equals(new Edge(a, c)) && edge.hashCode() == new Edge(a, c).hashCode();
        assert edge.createTriangle(b).getVertex(2) == b && edge.createTriangle2(b).getVertex(1) == b;
        var flat = new Triangle(a, a, b);
        assert !flat.above(Vector3.ZERO) && !flat.below(Vector3.ZERO);
        System.out.println("RF_RESULT planes " + t.tag("test") + " " + edge + " " + edge.createTriangle2(b));
    }

    private static ConvexPolyhedralRegion tetrahedron() {
        var mesh = new ConvexPolyhedralRegion((World) null);
        for (var point : List.of(ORIGIN, EAST, UP, SOUTH)) assert mesh.addVertex(point);
        return mesh;
    }

    private static void cachedFace() {
        var mesh = tetrahedron();
        var copy = (ConvexPolyhedralRegion) mesh.clone();
        assert copy.getTriangles().iterator().next() == mesh.getTriangles().iterator().next();
        var hit = BlockVector3.ONE;
        // The first plane preview survives the fourth click until a rejection
        // by an active face. Clones then diverge independently.
        boolean first = mesh.contains(hit);
        assert !mesh.contains(BlockVector3.at(4, 4, 0));
        boolean after = mesh.contains(hit);
        boolean copied = copy.contains(hit);
        assert !mesh.addVertex(ORIGIN);
        System.out.println("RF_RESULT clipped " + first + " " + after + " " + copied + " " + mesh.getTriangles());
        copy.shift(BlockVector3.at(-19, 2, 7));
        assert copy.contains(BlockVector3.at(-18, 3, 8));
        System.out.println("RF_RESULT translated " + copy.getVertices() + " " + copy.getCenter() + " " + mesh.getCenter());
    }

    private static void backlog() {
        var mesh = new ConvexPolyhedralRegion((World) null);
        var live = mesh.getVertices();
        for (var point : List.of(ORIGIN, EAST, EAST.multiply(2))) assert mesh.addVertex(point);
        assert !mesh.isDefined() && live.size() == 2 && mesh.getVertices().size() == 3;
        mesh.getVertices().clear();
        assert mesh.getVertices().size() == 3;
        assert mesh.addVertex(SOUTH) && mesh.addVertex(SOUTH.multiply(2));
        assert mesh.isDefined() && mesh.getTriangles().size() == 2;
        System.out.println("RF_RESULT deferred " + mesh.getVertices() + " " + mesh.getCenter() + " " + mesh.getVolume());
        assert mesh.addVertex(UP);
        assert mesh.addVertex(BlockVector3.at(7, 5, -6));
        assert mesh.addVertex(BlockVector3.at(-3, -2, 1));
        assert live.size() == mesh.getVertices().size();
        long digest = 1;
        int count = 0;
        for (var point : mesh) {
            digest = ((digest * 31 + point.x()) * 31 + point.y()) * 31 + point.z();
            count++;
        }
        System.out.println("RF_RESULT horizon " + count + " " + digest + " " + mesh.getCenter() + " " + mesh.getVertices()
            + " " + mesh.getTriangles());
        mesh.clear();
        assert live.isEmpty() && mesh.getMinimumPoint() == null && !mesh.contains(ORIGIN);
    }

    private static void suppliedTriangle() {
        var mesh = tetrahedron();
        assert !mesh.addVertex(ORIGIN);
        assert mesh.contains(ORIGIN);
        var faces = mesh.getTriangles();
        var calls = new ArrayList<String>();
        var custom = new Triangle(ORIGIN.toVector3(), EAST.toVector3(), UP.toVector3()) {
            @Override public boolean above(Vector3 point) {
                calls.add(point.toString());
                return true;
            }
        };
        faces.add(custom);
        assert !mesh.contains(ORIGIN);
        assert faces.remove(custom);
        assert !mesh.contains(ORIGIN);
        assert !mesh.addVertex(ORIGIN);
        assert mesh.contains(ORIGIN);
        System.out.println("RF_RESULT callback " + calls);
    }

    private static void selector() throws Exception {
        var limits = new SelectorLimits() {
            @Override public Optional<Integer> getPolygonVertexLimit() { throw new AssertionError(); }
            @Override public Optional<Integer> getPolyhedronVertexLimit() { return Optional.of(3); }
        };
        var selector = new ConvexPolyhedralRegionSelector();
        assert selector.selectPrimary(ORIGIN, limits);
        assert selector.selectSecondary(EAST, limits);
        assert selector.selectSecondary(UP, limits);
        assert selector.selectSecondary(SOUTH, limits);
        assert !selector.selectSecondary(BlockVector3.ONE, limits);
        var events = new ArrayList<String>();
        var actor = (Actor) Proxy.newProxyInstance(Actor.class.getClassLoader(), new Class<?>[] { Actor.class },
            (self, method, params) -> {
                if (!method.getName().equals("dispatchCUIEvent")) throw new AssertionError(method);
                var event = (CUIEvent) params[0];
                events.add(event.getTypeId() + Arrays.toString(event.getParameters()));
                return null;
            });
        var session = new LocalSession();
        session.setCUISupport(true);
        selector.describeCUI(session, actor);
        selector.describeLegacyCUI(session, actor);
        var copy = new ConvexPolyhedralRegionSelector(selector);
        selector.clear();
        assert !selector.isDefined() && selector.getPrimaryPosition().equals(ORIGIN);
        assert copy.isDefined() && copy.getSelectionInfoLines().size() == 2;
        System.out.println("RF_RESULT convex-cui " + events);
        var converted = new ConvexPolyhedralRegionSelector(new CuboidRegionSelector(null, EAST, UP.add(SOUTH)));
        var region = (ConvexPolyhedralRegion) converted.getRegion();
        System.out.println("RF_RESULT converted " + region.getVertices() + " " + region.getTriangles().size()
            + " " + converted.getPrimaryPosition());
    }

    public static void main(String[] args) throws Exception {
        triangles();
        cachedFace();
        backlog();
        suppliedTriangle();
        selector();
    }
}
