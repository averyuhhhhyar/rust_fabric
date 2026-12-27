// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.cui.CUIEvent;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector2;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.geom.Polygons;
import com.sk89q.worldedit.regions.CylinderRegion;
import com.sk89q.worldedit.regions.EllipsoidRegion;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.iterator.FlatRegion3DIterator;
import com.sk89q.worldedit.regions.iterator.FlatRegionIterator;
import com.sk89q.worldedit.regions.selector.CylinderRegionSelector;
import com.sk89q.worldedit.regions.selector.EllipsoidRegionSelector;
import com.sk89q.worldedit.regions.selector.SphereRegionSelector;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.NoSuchElementException;

/** Run the same compiled caller on each implementation in a separate JVM. */
public final class RoundChecks {
    private RoundChecks() {}

    private static String points(Region region) {
        long digest = 1;
        int count = 0;
        var iterator = region.iterator();
        while (iterator.hasNext()) {
            var point = iterator.next();
            assert region.contains(point);
            digest = ((digest * 31 + point.x()) * 31 + point.y()) * 31 + point.z();
            count++;
        }
        try {
            iterator.next();
            throw new AssertionError("Iteration continued past the last point");
        } catch (NoSuchElementException expected) {
            return count + "/" + digest + "/" + region.getChunks().stream().map(Object::toString).sorted().toList();
        }
    }

    private static void volumes() {
        var center = BlockVector3.at(-17, -2, 16);
        var cylinder = new CylinderRegion(center, Vector2.at(2, 3), -4, -1);
        assert cylinder.getVolume() == 109;
        var ellipsoid = new EllipsoidRegion(center, Vector3.at(3, 1, 2));
        System.out.println("RF_RESULT round " + cylinder.getVolume() + " " + points(cylinder) + " "
            + ellipsoid.getVolume() + " " + points(ellipsoid));
        var large = new EllipsoidRegion(center, Vector3.at(Integer.MAX_VALUE, 1700000207, 2100000039));
        cylinder.setRadius(Vector2.at(17.25, 8.75));
        ellipsoid.setRadius(Vector3.at(0.1, 2.125, 0.9));
        System.out.println("RF_RESULT decimal " + cylinder.getVolume() + " " + points(cylinder) + " "
            + ellipsoid.getVolume() + " " + points(ellipsoid) + " " + large.getVolume());
        ellipsoid.setRadius(Vector3.at(3.01e20, 7.000002, 0.4999999));
        System.out.println("RF_RESULT wide " + ellipsoid.getVolume());
        ellipsoid.setRadius(Vector3.at(Double.NaN, 1, 2));
        try {
            ellipsoid.getVolume();
            throw new AssertionError("NaN volume");
        } catch (NumberFormatException expected) {
            assert !ellipsoid.contains(center);
        }
    }

    private static void resize() throws Exception {
        var cylinder = new CylinderRegion();
        assert cylinder.setY(-8) && cylinder.setY(19) && !cylinder.setY(-4);
        cylinder.setCenter(BlockVector2.at(-17, 16));
        cylinder.setRadius(Vector2.at(4.125, 8));
        var original = cylinder.clone();
        cylinder.expand(BlockVector3.at(3, -2, -1), BlockVector3.at(-1, 11, -3));
        cylinder.contract(BlockVector3.at(14, -98, 6), BlockVector3.at(0, 8, 0));
        cylinder.shift(BlockVector3.at(3, -7, -2));
        var oval = new EllipsoidRegion(BlockVector3.ZERO, Vector3.at(5, 4, 3));
        oval.expand(BlockVector3.at(3, 4, -6), BlockVector3.at(-1, -2, -4));
        oval.contract(BlockVector3.at(2, 2, 2));
        var saved = oval.clone();
        oval.shift(BlockVector3.ONE);
        System.out.println("RF_RESULT resized " + cylinder + " " + original + " " + oval + " " + saved);
        var flat = new FlatRegionIterator(original);
        var iterator = new FlatRegion3DIterator(original, flat);
        assert iterator.next().y() == original.getMinimumY();
        var heights = new FlatRegion3DIterator(original, List.of(BlockVector2.ZERO).iterator());
        for (int y = -8; y <= 19; y++) assert heights.next().equals(BlockVector3.at(0, y, 0));
        assert !heights.hasNext();
    }

    private static void outline() {
        var shape = new CylinderRegion(BlockVector3.at(-9, 1, -5), Vector2.at(397, 189), -3, 5);
        long digest = 1;
        var points = shape.polygonize(-1);
        for (var point : points) digest = (digest * 31 + point.x()) * 31 + point.z();
        assert points.size() > 1024;
        assert shape.polygonize(points.size()).size() == points.size() - 1;
        assert shape.polygonize(1).isEmpty();
        try {
            shape.polygonize(0);
            throw new AssertionError("Zero point cap");
        } catch (IllegalArgumentException expected) {
            System.out.println("RF_RESULT outline " + points.size() + " " + digest + " " + shape.polygonize(7)
                + " " + Polygons.polygonizeCylinder(BlockVector2.ZERO, Vector2.at(0.5, 0.5), 8));
        }
    }

    private static void selectors() throws Exception {
        var events = new ArrayList<String>();
        var actor = (Actor) Proxy.newProxyInstance(Actor.class.getClassLoader(), new Class<?>[] { Actor.class },
            (self, method, params) -> {
                switch (method.getName()) {
                    case "printInfo", "printError" -> events.add(((TranslatableComponent) params[0]).key());
                    case "dispatchCUIEvent" -> {
                        var event = (CUIEvent) params[0];
                        events.add(event.getTypeId() + Arrays.toString(event.getParameters()));
                    }
                    default -> throw new AssertionError(method);
                }
                return null;
            });
        var session = new LocalSession();
        session.setCUISupport(true);
        var primary = BlockVector3.at(4, 12, -7);
        var secondary = BlockVector3.at(-5, 1, -3);
        var cylinder = new CylinderRegionSelector();
        assert cylinder.selectSecondary(primary, null) && !cylinder.isDefined();
        cylinder.explainSecondarySelection(actor, session, primary);
        assert cylinder.selectPrimary(primary, null) && !cylinder.selectPrimary(primary, null);
        try {
            cylinder.getPrimaryPosition();
            throw new AssertionError("Incomplete cylinder position");
        } catch (IncompleteRegionException expected) {
            assert !cylinder.isDefined();
        }
        assert cylinder.selectSecondary(secondary, null) && cylinder.selectSecondary(BlockVector3.ONE, null);
        assert cylinder.getPrimaryPosition().y() == 6;
        cylinder.describeCUI(session, actor);
        cylinder.describeLegacyCUI(session, actor);
        var copy = new CylinderRegionSelector(cylinder);
        cylinder.clear();
        System.out.println("RF_RESULT cylinder-cui " + events + " " + copy.getRegion()
            + " " + copy.getSelectionInfoLines().size());
        events.clear();
        var oval = new EllipsoidRegionSelector();
        assert !oval.selectSecondary(secondary, null) && oval.getPrimaryPosition().equals(BlockVector3.ZERO);
        assert oval.selectPrimary(primary, null) && oval.selectSecondary(secondary, null);
        var sphere = new SphereRegionSelector(oval);
        sphere.describeCUI(session, actor);
        assert sphere.selectSecondary(BlockVector3.at(1, 8, -7), null);
        sphere.describeLegacyCUI(session, actor);
        System.out.println("RF_RESULT sphere-cui " + events + " " + oval.getRegion() + " " + sphere.getRegion()
            + " " + sphere.getSelectionInfoLines().size());
    }

    public static void main(String[] args) throws Exception {
        volumes();
        resize();
        outline();
        selectors();
    }
}
