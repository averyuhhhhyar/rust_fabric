// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.math.BlockVector3;
import net.minecraft.commands.CommandSourceStack;

/** A thread-bound view of one command assignment, never of its replacement. */
public final class LiveMask implements Mask {
    public interface Owner extends LiveEdits.Owner {
        Mask maskForCommand(long binding);
    }

    private final Owner owner;
    private final long generation;

    public LiveMask(Owner owner, long generation) {
        this.owner = owner;
        this.generation = generation;
    }

    public boolean matches(Owner current, long version) {
        return current == owner && generation == version;
    }

    @Override public boolean test(BlockVector3 point) {
        var player = owner.historyPlayer();
        int answer = CommandMasks.test(player, generation, point.x(), point.y(), point.z());
        if (answer < 0) throw new IllegalStateException("The command mask is stale or busy");
        return answer != 0;
    }

    /** Only arbitrary JVM masks use this path. A callback can remove its session. */
    public static int invoke(CommandSourceStack source, long binding, int x, int y, int z) {
        var player = source.getPlayer();
        if (player == null || player.hasDisconnected()) return -1;
        var actor = FabricAdapter.get().fromNativePlayer(player);
        var session = WorldEdit.getInstance().getSessionManager().getIfPresent(actor);
        if (!(session instanceof Owner live)) return -1;
        Mask current = live.maskForCommand(binding);
        if (current == null) return -1;
        boolean accepted = current.test(BlockVector3.at(x, y, z));
        if (live.maskForCommand(binding) != current) return -1;
        return accepted ? 1 : 0;
    }
}
