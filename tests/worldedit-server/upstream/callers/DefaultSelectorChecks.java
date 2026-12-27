// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.regions.selector.RegionSelectorType;
import com.sk89q.worldedit.world.NullWorld;

public final class DefaultSelectorChecks {
    private DefaultSelectorChecks() {}

    public static void main(String[] args) {
        var session = new LocalSession();
        var world = NullWorld.getInstance();
        var first = session.getRegionSelector(world);
        assert session.getDefaultRegionSelector() == null;
        session.postLoad();
        assert first == session.getRegionSelector(world);
        assert !session.compareAndResetDirty();
        try {
            session.setDefaultRegionSelector(null);
            throw new AssertionError("Accepted null default");
        } catch (NullPointerException expected) {
            assert !session.isDirty();
        }
        System.out.println("RF_RESULT initial " + first.getClass().getSimpleName());

        for (var kind : RegionSelectorType.values()) {
            var before = session.getRegionSelector(world);
            var detached = kind.createSelector();
            assert detached.getClass() == kind.getSelectorClass() && detached.getWorld() == null;
            assert detached != kind.createSelector();
            session.setDefaultRegionSelector(kind);
            assert session.isDirty() && session.compareAndResetDirty() && !session.compareAndResetDirty();
            assert session.getRegionSelector(world) == before;
            session.setDefaultRegionSelector(kind);
            assert session.compareAndResetDirty();
            session.postLoad();
            assert !session.isDirty() && session.getSelectionWorld() == null;
            var current = session.getRegionSelector(world);
            assert current.getClass() == kind.getSelectorClass() && current != before && current != detached;
            session.postLoad();
            assert session.getRegionSelector(world) != current;
            assert !session.isDirty() && session.getDefaultRegionSelector() == kind;
            System.out.println("RF_RESULT default " + kind + " " + current.getClass().getSimpleName()
                + " " + current.isDefined());
        }
    }
}
