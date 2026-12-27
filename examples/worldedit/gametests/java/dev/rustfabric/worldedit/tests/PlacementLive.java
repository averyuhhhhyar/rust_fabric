// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.session.Placement;
import com.sk89q.worldedit.session.PlacementType;
import java.util.function.Consumer;
import net.minecraft.gametest.framework.GameTestHelper;

/** Verify a single-block selection set by the command layer, without writing the anchored positions. */
final class PlacementLive {
    private PlacementLive() {}

    @SuppressWarnings("deprecation")
    static void run(GameTestHelper test, Player actor, LocalSession session, Consumer<String> command,
                    BlockVector3 selected) throws Exception {
        var initial = session.getPlacement();
        try {
            var pin = new Placement(PlacementType.POS1, BlockVector3.UNIT_X);
            session.setPlacement(pin);
            test.assertTrue(session.getPlacement() == pin
                    && session.getPlacementPosition(actor).equals(selected.add(1, 0, 0)), "Lost API offset");
            command.accept("/toggleplace");
            test.assertTrue(session.getPlacement().placementType() == PlacementType.PLAYER, "Single slash toggle");
            command.accept("//toggleplace");
            test.assertTrue(session.isPlaceAtPos1() && session.getPlacementPosition(actor).equals(selected),
                    "Toggle retained the old POS1 offset");
            test.assertTrue(!session.togglePlacementPosition(), "Deprecated API toggle");
            command.accept("/placement min 2 1,0,0");
            test.assertTrue(session.getPlacement().placementType() == PlacementType.MIN
                    && session.getPlacementPosition(actor).equals(selected.add(2, 0, 0)), "Minimum placement");
            command.accept("//placement max 0,-1,1");
            test.assertTrue(session.getPlacement().placementType() == PlacementType.MAX
                    && session.getPlacementPosition(actor).equals(selected.add(0, -1, 1)), "Maximum placement");
            command.accept("//placement here");
            var fixed = session.getPlacement();
            test.assertTrue(fixed.placementType() == PlacementType.WORLD
                    && fixed.offset().equals(actor.getBlockLocation().toVector().toBlockPoint()), "Unresolved HERE");
            try {
                session.setPlacement(new Placement(PlacementType.HERE, BlockVector3.ZERO));
                throw new AssertionError("HERE is only a command argument");
            } catch (IllegalStateException expected) {
                test.assertTrue(session.getPlacement() == fixed, "Invalid placement changed the command anchor");
            }
        } finally {
            session.setPlacement(initial);
        }
        System.out.println("RF_PLACEMENT command aliases, selector anchors, offsets and API identity OK");
    }
}
