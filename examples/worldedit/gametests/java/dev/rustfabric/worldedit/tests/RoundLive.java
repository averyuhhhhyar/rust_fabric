// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector2;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.regions.RegionOperationException;
import com.sk89q.worldedit.regions.selector.CylinderRegionSelector;
import com.sk89q.worldedit.regions.selector.EllipsoidRegionSelector;
import com.sk89q.worldedit.regions.selector.SphereRegionSelector;
import java.util.function.Consumer;
import net.minecraft.gametest.framework.GameTestHelper;

final class RoundLive {
    private RoundLive() {}

    static void run(GameTestHelper test, CoreMcPlayer actor, LocalSession view, Consumer<String> run) throws Exception {
        var world = actor.getWorld();
        run.accept("//sel");
        run.accept("//sel cyl");
        run.accept("//pos1 -4,160,3");
        var selector = view.getRegionSelector(world);
        test.assertTrue(selector instanceof CylinderRegionSelector && !selector.isDefined(), "Partial cylinder");
        run.accept("//pos2 -1,157,6");
        run.accept("//pos2 -7,162,2");
        test.assertTrue(view.getRegionSelector(world) == selector
            && selector.getPrimaryPosition().equals(BlockVector3.at(-4, 159, 3))
            && ((CylinderRegionSelector) selector).getRegion().getRadius().equals(Vector2.at(3, 3))
            && selector.getRegion().getHeight() == 6, "Cylinder radius and vertical endpoints");
        // Rendering a translated region error needs a configured platform.
        var copy = selector.getRegion().clone();
        var before = copy.toString();
        try {
            copy.expand(BlockVector3.at(2, 4, 1));
            throw new AssertionError("Odd horizontal cylinder change accepted");
        } catch (RegionOperationException expected) {
            test.assertTrue(copy.toString().equals(before), "Odd change partially updated cylinder");
        }
        run.accept("//sel");
        run.accept("//sel ellipsoid");
        run.accept("//pos1 4,160,3");
        run.accept("//pos2 7,156,3");
        test.assertTrue(view.getRegionSelector(world) instanceof EllipsoidRegionSelector oval
            && oval.getRegion().getRadius().equals(Vector3.at(3, 4, 0)), "Ellipsoid radii");
        run.accept("//sel sphere");
        run.accept("//pos2 7,156,3");
        test.assertTrue(view.getRegionSelector(world) instanceof SphereRegionSelector sphere
            && sphere.getRegion().getRadius().equals(Vector3.at(5, 5, 5)), "Spherical distance");
        run.accept("//sel");
        run.accept("//sel cuboid");
        System.out.println("RF_ROUND typed round command selections OK");
    }
}
