// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.RegenOptions;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import net.minecraft.gametest.framework.GameTestHelper;

/** Never write back to the source level. Observe a plugin's independent extent. */
final class RegenLive {
    private RegenLive() {}

    private static final class Sink extends NullWorld {
        final List<String> events = new ArrayList<>();
        RuntimeException failure;

        @Override
        public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 at, T block, SideEffectSet effects) {
            if (!(block instanceof BaseBlock)) throw new AssertionError("Missing full block");
            events.add("block " + at);
            if (failure != null && events.size() == 2) throw failure;
            return false;
        }

        @Override public boolean setBiome(BlockVector3 at, BiomeType biome) {
            if (biome == null) throw new AssertionError("Missing biome");
            events.add("biome " + at);
            return false;
        }
    }

    static void run(GameTestHelper test, World source, BlockVector3 origin) {
        dev.rustfabric.worldedit.generation.FlatTileLive.run(test);
        var destination = new Sink();
        // Keep one target chunk while varying both the layer and the horizontal coordinate.
        var last = origin.add((origin.x() & 15) == 15 ? -1 : 1, 1, 0);
        var region = new CuboidRegion(source, origin, last) {
            @Override public Iterator<BlockVector3> iterator() {
                return List.of(last, origin, last).iterator();
            }
            @Override public boolean contains(BlockVector3 point) {
                return point.equals(origin) || point.equals(last);
            }
        };
        try {
            source.regenerate(region, destination, RegenOptions.builder().seed(0L).build());
            throw new AssertionError("Seed override accepted");
        } catch (UnsupportedOperationException expected) {
            test.assertTrue(expected.getMessage().equals("26.1+ worldgen does not support overriding the seed for regen"),
                "Unexpected seed refusal");
        }
        var malformed = new CuboidRegion(source, origin, last) {
            @Override public Iterator<BlockVector3> iterator() {
                return List.of(origin, last.add(0, 1, 0)).iterator();
            }
        };
        try {
            source.regenerate(malformed, destination);
            throw new AssertionError("Iterator escaped its bounds");
        } catch (IllegalStateException expected) {
            test.assertTrue(expected.getCause() instanceof IllegalArgumentException, "Incorrect layout failure");
        }
        test.assertTrue(destination.events.isEmpty(), "Invalid request applied a partial edit");
        var options = RegenOptions.builder().regenBiomes(true).build();
        test.assertTrue(source.regenerate(region, destination, options), "Failed terrain replay");
        test.assertTrue(destination.events.equals(List.of("block " + last, "biome " + last,
            "block " + origin, "biome " + origin, "block " + last, "biome " + last)), "Wrong terrain order");

        if (!FlatTerrain.column(test.getLevel(), origin.y(), new int[1]).isEmpty()) {
            destination.events.clear();
            destination.failure = new IllegalArgumentException("extent");
            try {
                source.regenerate(region, destination);
                throw new AssertionError("Failed extent reported success");
            } catch (IllegalStateException expected) {
                test.assertTrue(expected.getCause() == destination.failure, "Extent failure replaced");
                test.assertTrue(destination.events.equals(List.of("block " + last, "block " + origin)),
                    "Unexpected terrain prefix");
            }
        }
        System.out.println("RF_REGEN_API seed, layout, order, repeated visits and biome callbacks OK");
    }
}
