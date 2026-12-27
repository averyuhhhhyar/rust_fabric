// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.coremc.internal.CoreMcWorld;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.history.change.BiomeChange3D;
import com.sk89q.worldedit.history.change.BlockChange;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import java.io.IOException;
import java.util.Arrays;
import java.util.UUID;
import java.util.function.Function;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;

/** JVM-side identity and invocation only. Rust owns ordering, retention and the cursor. */
public final class LiveEdits {
    public interface Owner {
        LiveEdits edits();
        ServerPlayer historyPlayer();
    }

    @FunctionalInterface
    public interface Replay {
        void apply(EditSession edit, BlockBag bag, Actor actor, boolean undo);
    }

    private final Owner session;
    private final String identity;
    private final long binding;
    private EditSession[] edits = new EditSession[16];
    private Replay replay;

    public LiveEdits(Owner session, String identity, long binding) {
        this.session = session;
        this.identity = identity;
        this.binding = binding;
    }

    private void retain(byte[] mask) {
        for (int i = 0; i < edits.length; i++) {
            int index = i >>> 3;
            if (index >= mask.length || (mask[index] & (1 << (i & 7))) == 0) edits[i] = null;
        }
    }

    private void store(int slot, EditSession edit) {
        // Grow for the actual occurrence, never for an unbounded setting.
        if (slot == edits.length) edits = Arrays.copyOf(edits, edits.length * 2);
        edits[slot] = edit;
    }

    private void checkOwner() {
        if (session.edits() != this) throw new IllegalStateException("Detached history");
    }

    public void clear(boolean retire) {
        if (!retire) checkOwner();
        if (!HistoryBindings.clear(identity, binding, retire) && !retire) {
            throw new IllegalStateException("History is already in use");
        }
        Arrays.fill(edits, null);
        replay = null;
    }

    public void remember(EditSession edit, Replay callback) {
        checkOwner();
        if (LocalSession.MAX_HISTORY_SIZE == 0) {
            clear(false);
            return;
        }
        if (!(edit.getWorld() instanceof CoreMcWorld world)) {
            throw new IllegalArgumentException("A command history entry requires a live server world");
        }
        var level = world.getWorld();
        byte[] kept = new byte[edits.length >>> 3];
        int slot = HistoryBindings.remember(session.historyPlayer(), binding,
                level.dimension().identifier().toString(), HistoryWorld.identify(level), LocalSession.MAX_HISTORY_SIZE, kept);
        if (slot < 0) throw new IllegalStateException("Cannot publish edit to the live session");
        retain(kept);
        store(slot, edit);
        replay = callback;
    }

    private static LiveEdits lookup(ServerLevel level, String identity, long binding) {
        var player = level.getServer().getPlayerList().getPlayer(UUID.fromString(identity));
        if (player == null || player.hasDisconnected()) return null;
        var actor = FabricAdapter.get().fromNativePlayer(player);
        var session = WorldEdit.getInstance().getSessionManager().getIfPresent(actor);
        if (!(session instanceof Owner owner)) return null;
        var live = owner.edits();
        return live != null && live.binding == binding ? live : null;
    }

    public static void retain(ServerLevel level, String identity, long binding, byte[] mask) {
        var live = lookup(level, identity, binding);
        if (live != null) live.retain(mask);
    }

    public static boolean command(CommandSourceStack source, String identity, long binding, int slot, boolean redo) {
        var live = lookup(source.getLevel(), identity, binding);
        if (live == null) return false;
        var edit = live.edits[slot];
        if (edit == null || !(edit.getWorld() instanceof CoreMcWorld world) || world.getWorld() != source.getLevel()) {
            return false;
        }
        var actor = FabricAdapter.get().adaptCommandSource(source);
        var bag = actor instanceof Player player ? ((LocalSession) live.session).getBlockBag(player) : null;
        live.replay.apply(edit, bag, actor, !redo);
        WorldEdit.getInstance().flushBlockBag(actor, edit);
        return true;
    }

    // The direct API must return the exact remembered object. Keep the
    // caller's bag, actor and any thrown exception in this synchronous frame.
    private static final class Attempt {
        final LiveEdits live;
        final BlockBag bag;
        final Actor actor;
        final boolean redo;
        final Function<World, EditSession> factory;
        EditSession edit;
        RuntimeException failure;

        Attempt(LiveEdits live, BlockBag bag, Actor actor, boolean redo, Function<World, EditSession> factory) {
            this.factory = factory;
            this.live = live;
            this.bag = bag;
            this.actor = actor;
            this.redo = redo;
        }
    }

    public static boolean materialize(Object raw, String dimension, long instance, int slot, int[] rows,
                                      int blocks, byte[] previous, byte[] current, String palette) {
        if (rows.length % 5 != 0 || rows.length > 65_536 * 5 || blocks < 0 || blocks > rows.length / 5) {
            return false;
        }
        var request = (Attempt) raw;
        var live = request.live;
        var server = live.session.historyPlayer().level().getServer();
        var level = server.getLevel(ResourceKey.create(Registries.DIMENSION, Identifier.parse(dimension)));
        if (level == null || HistoryWorld.identify(level) != instance) return false;
        var names = palette.isEmpty() ? new String[0] : palette.split("\n");
        var biomes = new BiomeType[names.length];
        if (names.length != 0) {
            var registry = level.registryAccess().lookupOrThrow(Registries.BIOME);
            for (int i = 0; i < names.length; i++) {
                var id = Identifier.tryParse(names[i]);
                if (id == null || registry.getValue(id) == null) return false;
                biomes[i] = BiomeType.REGISTRY.get(names[i]);
                if (biomes[i] == null) return false;
            }
        }
        // The archived edit records changes only. Publish it after the
        // complete page has resolved against this exact world instance.
        var edit = request.factory.apply(FabricAdapter.get().fromNativeWorld(level));
        try (edit) {
            var changes = edit.getChangeSet();
            var oldTags = new TransferTags(previous);
            var newTags = new TransferTags(current);
            for (int i = 0; i < blocks * 5; i += 5) {
                var before = BlockStateIdAccess.getBlockStateById(rows[i + 3]);
                var after = BlockStateIdAccess.getBlockStateById(rows[i + 4]);
                if (before == null || after == null) return false;
                var point = BlockVector3.at(rows[i], rows[i + 1], rows[i + 2]);
                changes.add(new BlockChange(point, oldTags.block(i / 5, before), newTags.block(i / 5, after)));
            }
            oldTags.finish();
            newTags.finish();
            for (int i = blocks * 5; i < rows.length; i += 5) {
                int oldIndex = rows[i + 3];
                int newIndex = rows[i + 4];
                if (oldIndex < 0 || oldIndex >= biomes.length || newIndex < 0 || newIndex >= biomes.length) {
                    return false;
                }
                var point = BlockVector3.at(rows[i], rows[i + 1], rows[i + 2]);
                changes.add(new BiomeChange3D(point, biomes[oldIndex], biomes[newIndex]));
            }
        } catch (IOException malformed) {
            return false;
        }
        if (live.session.edits() != live) return false;
        live.store(slot, edit);
        return true;
    }

    public static boolean invoke(Object raw, int slot, long instance) {
        var request = (Attempt) raw;
        var live = request.live;
        var edit = live.edits[slot];
        if (edit == null || !(edit.getWorld() instanceof CoreMcWorld world)
                || HistoryWorld.identify(world.getWorld()) != instance) return false;
        request.edit = edit;
        try {
            live.replay.apply(edit, request.bag, request.actor, !request.redo);
            return true;
        } catch (RuntimeException failure) {
            // Undo claims the entry before invoking user changes. A failed
            // redo remains available for another attempt.
            request.failure = failure;
            return !request.redo;
        }
    }

    public EditSession step(BlockBag bag, Actor actor, boolean redo, Replay callback,
                            Function<World, EditSession> factory) {
        checkOwner();
        replay = callback;
        var request = new Attempt(this, bag, actor, redo, factory);
        int status = HistoryBindings.step(request, identity, binding, redo);
        if (request.failure != null) throw request.failure;
        if (status == -2) throw new UnsupportedOperationException("Use the history command for a native edit");
        if (status < 0) throw new IllegalStateException("The history entry is unavailable");
        return request.edit;
    }
}
