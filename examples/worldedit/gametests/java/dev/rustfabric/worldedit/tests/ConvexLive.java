// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.ConvexPolyhedralRegion;
import com.sk89q.worldedit.regions.selector.ConvexPolyhedralRegionSelector;
import java.util.function.Consumer;
import net.minecraft.gametest.framework.GameTestHelper;

final class ConvexLive {
    private ConvexLive() {}

    static void run(GameTestHelper test, CoreMcPlayer actor, LocalSession view, Consumer<String> run) throws Exception {
        var world = actor.getWorld();
        run.accept("//sel");
        run.accept("//sel convex");
        run.accept("//pos1 2,160,-2");
        run.accept("//pos2 4,160,-2");
        run.accept("//pos2 6,160,-2");
        var selector = view.getRegionSelector(world);
        test.assertTrue(selector instanceof ConvexPolyhedralRegionSelector && !selector.isDefined(),
            "Collinear vertices defined a convex region");
        var region = (ConvexPolyhedralRegion) selector.getIncompleteRegion();
        test.assertTrue(region.getVertices().size() == 3 && region.getMaximumPoint().x() == 4,
            "Collinear backlog changed bounds");
        run.accept("//pos2 2,164,-2");
        test.assertTrue(view.getRegionSelector(world) == selector && selector.getRegion() == region
            && region.getTriangles().size() == 2 && region.getMaximumPoint().x() == 4,
            "Planar selector identity or bounds");
        run.accept("//pos2 2,160,2");
        test.assertTrue(view.getSelection(world) == region && region.getVertices().size() == 5
            && region.getMaximumPoint().x() == 6 && region.getTriangles().size() >= 4
            && selector.getPrimaryPosition().equals(BlockVector3.at(2, 160, -2)),
            "Deferred hull vertices and command faces");
        var before = region.getCenter();
        try {
            region.expand(BlockVector3.ONE);
            throw new AssertionError("Expanded convex region");
        } catch (com.sk89q.worldedit.regions.RegionOperationException expected) {
            test.assertTrue(before.equals(region.getCenter()), "Convex expansion changed geometry");
        }
        run.accept("//sel");
        run.accept("//sel cuboid");
        System.out.println("RF_CONVEX typed convex command mesh OK");
    }
}
