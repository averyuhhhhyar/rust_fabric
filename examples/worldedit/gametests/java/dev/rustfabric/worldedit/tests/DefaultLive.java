// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.ExtendingCuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.RegionSelectorType;
import java.util.function.Consumer;
import net.minecraft.gametest.framework.GameTestHelper;

final class DefaultLive {
    private DefaultLive() {}

    static void run(GameTestHelper test, CoreMcPlayer actor, LocalSession session, Consumer<String> run) {
        var world = actor.getWorld();
        var aliases = new String[] { "cuboid", "extend", "cyl", "sphere", "ellipsoid", "poly", "convex" };
        session.compareAndResetDirty();
        for (var kind : RegionSelectorType.values()) {
            run.accept("//sel -d " + aliases[kind.ordinal()]);
            test.assertTrue(session.compareAndResetDirty() && !session.isDirty(), "Unobserved preference write");
            test.assertTrue(session.getDefaultRegionSelector() == kind
                && session.getRegionSelector(world).getClass() == kind.getSelectorClass(), "Command default " + kind);
        }
        run.accept("//sel -d convex");
        test.assertTrue(session.isDirty() && session.compareAndResetDirty(), "Repeated default was not dirty");
        run.accept("//sel cuboid");
        var selected = session.getRegionSelector(world);
        test.assertTrue(selected.getClass() == CuboidRegionSelector.class && !session.isDirty()
            && session.getDefaultRegionSelector() == RegionSelectorType.CONVEX_POLYHEDRON,
            "A temporary switch replaced the saved default");
        session.setDefaultRegionSelector(RegionSelectorType.EXTENDING_CUBOID);
        test.assertTrue(session.compareAndResetDirty() && session.getRegionSelector(world) == selected,
            "Setting the default discarded the active selector");
        session.postLoad();
        test.assertTrue(!session.isDirty() && session.getSelectionWorld() == null
            && session.getRegionSelector(world) instanceof ExtendingCuboidRegionSelector, "Reload did not reset selection");
        run.accept("//pos1 3,160,3");
        test.assertTrue(session.getRegionSelector(world) instanceof ExtendingCuboidRegionSelector
            && session.isSelectionDefined(world), "Command did not use the reloaded selector");
        run.accept("//sel");
        run.accept("//sel -d cuboid");
        session.compareAndResetDirty();
        System.out.println("RF_DEFAULTS selector preference and reload OK");
    }
}
