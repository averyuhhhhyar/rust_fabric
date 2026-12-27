// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.RegenOptions;
import com.sk89q.worldedit.world.World;
import java.util.OptionalLong;

/** No server required. The registered integration test drives the real generator. */
public final class RegenChecks {
    private RegenChecks() {}

    private static final class Destination extends NullWorld {
        private final Region expected;
        private int count;

        Destination(Region expected) { this.expected = expected; }

        @Override public boolean regenerate(Region region, Extent extent, RegenOptions options) {
            assert region == expected;
            System.out.println("RF_RESULT forwarded " + ++count + " " + (extent == this) + " " + options);
            return options.shouldRegenBiomes();
        }
    }

    public static void main(String[] args) {
        var builder = RegenOptions.builder();
        var initial = builder.build();
        assert initial.getSeed().isEmpty() && !initial.shouldRegenBiomes();
        var seeded = builder.seed(Long.MIN_VALUE).regenBiomes(true).build();
        assert seeded.getSeed().equals(OptionalLong.of(Long.MIN_VALUE)) && seeded.shouldRegenBiomes();
        var other = builder.seed(Long.MAX_VALUE).build();
        assert other.getSeed().getAsLong() == Long.MAX_VALUE;
        assert !seeded.equals(other) && other.shouldRegenBiomes();
        var reset = builder.seed(null).regenBiomes(false).build();
        assert reset.equals(initial) && initial.equals(reset) && !reset.equals(seeded);
        assert reset.hashCode() == initial.hashCode();
        System.out.println("RF_RESULT defaults " + reset + " " + initial.hashCode());
        System.out.println("RF_RESULT extremes " + seeded + " " + seeded.hashCode() + " " + other);

        var region = new CuboidRegion(BlockVector3.at(-1, 1, -1), BlockVector3.at(0, 2, 0));
        var destination = new Destination(region);
        World world = destination;
        assert !world.regenerate(region, (EditSession) null);
        assert !world.regenerate(region, destination);
        assert world.regenerate(region, destination, seeded);
        assert destination.count == 3;
        var empty = NullWorld.getInstance();
        assert !empty.regenerate(region, destination, seeded);
        assert !empty.regenerate(region, destination);
        assert !empty.regenerate(region, (EditSession) null);
        System.out.println("RF_RESULT empty " + destination.count);
    }
}
