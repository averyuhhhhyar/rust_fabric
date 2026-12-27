// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.cui.CUIEvent;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.ExtendingCuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.ExtendingPolygonal2DRegionSelector;
import com.sk89q.worldedit.regions.selector.Polygonal2DRegionSelector;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Optional;

/** Compile once against WorldEdit and compare geometry and event order in isolation. */
public final class SelectorChecks {
    private SelectorChecks() {}

    private static SelectorLimits limits(int count) {
        return new SelectorLimits() {
            @Override public Optional<Integer> getPolygonVertexLimit() { return Optional.of(count); }
            @Override public Optional<Integer> getPolyhedronVertexLimit() { throw new AssertionError(); }
        };
    }

    public static void main(String[] args) throws Exception {
        var a = BlockVector3.at(3, 75, -3);
        var b = BlockVector3.at(-7, -28, 5);
        var c = BlockVector3.at(9, 12, 8);
        var extend = new ExtendingCuboidRegionSelector(null, a, b);
        assert extend.getPrimaryPosition().equals(a.getMinimum(b));
        assert extend.getRegion().getPos1().equals(a);
        assert !extend.selectSecondary(a, null);
        assert extend.selectSecondary(c, null);
        var copy = new ExtendingCuboidRegionSelector(new CuboidRegionSelector(null, b, a));
        assert copy.getRegion().getPos1().equals(a.getMinimum(b));
        System.out.println("RF_RESULT extend " + extend.getRegion().getMinimumPoint() + " "
            + extend.getRegion().getMaximumPoint() + " " + extend.getVolume());
        extend.clear();
        assert extend.selectSecondary(c, null) && extend.getVolume() == 1;
        assert !extend.selectPrimary(c, null);

        var polygon = new Polygonal2DRegionSelector();
        var limit = limits(2);
        assert polygon.selectSecondary(a, limit);
        try {
            polygon.getPrimaryPosition();
            throw new AssertionError("A secondary point assigned the primary");
        } catch (IncompleteRegionException expected) {
            assert !polygon.isDefined();
        }
        assert polygon.selectPrimary(a, limit);
        assert !polygon.selectSecondary(a.withY(3), limit);
        assert polygon.selectSecondary(b, limit) && polygon.selectSecondary(c, limit);
        assert !polygon.selectSecondary(BlockVector3.ZERO, limit);
        assert polygon.getPrimaryPosition().equals(a);
        var saved = new Polygonal2DRegionSelector(polygon);
        polygon.learnChanges();
        assert polygon.getPrimaryPosition().y() == b.y() && saved.getPrimaryPosition().equals(a);
        polygon.clear();
        assert saved.isDefined() && !polygon.isDefined();
        System.out.println("RF_RESULT polygon " + saved.getPointCount() + " " + saved.getVolume()
            + " " + saved.getRegion().getPoints() + " " + saved.getRegion().getMinimumY()
            + " " + saved.getRegion().getMaximumY());

        var square = List.of(BlockVector2.at(-4, -4), BlockVector2.at(4, -4),
            BlockVector2.at(4, 4), BlockVector2.at(-4, 4));
        var advanced = new ExtendingPolygonal2DRegionSelector(null, square, -2, 8);
        if (args.length == 0) {
            assert advanced.selectSecondary(BlockVector3.ZERO, limit);
            assert advanced.getRegion().getPoints().get(0).equals(BlockVector2.ZERO);
            assert !advanced.selectSecondary(BlockVector3.at(4, 17, 4), limit);
            assert advanced.selectSecondary(BlockVector3.at(5, 20, -2), limit);
            assert advanced.getPrimaryPosition().equals(BlockVector3.at(-4, -2, -4));
            System.out.println("RF_RESULT nearest " + advanced.getRegion().getPoints() + " " + advanced.getVolume());
        }

        var events = new ArrayList<String>();
        var actor = (Actor) Proxy.newProxyInstance(Actor.class.getClassLoader(), new Class<?>[] { Actor.class },
            (self, method, params) -> {
                switch (method.getName()) {
                    case "printInfo" -> events.add(((TranslatableComponent) params[0]).key());
                    case "dispatchCUIEvent" -> {
                        var event = (CUIEvent) params[0];
                        events.add(event.getTypeId() + Arrays.toString(event.getParameters()));
                    }
                    default -> throw new AssertionError(method);
                }
                return null;
            });
        var local = new LocalSession();
        local.setCUISupport(true);
        saved.explainPrimarySelection(actor, local, a);
        saved.explainSecondarySelection(actor, local, c);
        saved.describeLegacyCUI(local, actor);
        System.out.println("RF_RESULT polygon-cui " + events);
        events.clear();
        advanced.explainSecondarySelection(actor, local, b);
        extend.explainSecondarySelection(actor, local, c);
        System.out.println("RF_RESULT extended-cui " + events);
    }
}
