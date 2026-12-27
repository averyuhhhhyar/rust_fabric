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
import com.sk89q.worldedit.history.UndoContext;
import com.sk89q.worldedit.history.change.Change;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import java.io.IOException;
import java.lang.ref.WeakReference;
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

    // Only named, authorized history commands supply a cached name. Do not
    // synthesize a Player, reopen a profile or reactivate an idle session.
    private static LiveEdits cached(ServerLevel level, String name, String identity, long binding) {
        var session = WorldEdit.getInstance().getSessionManager().findByName(name);
        if (!(session instanceof Owner owner)) return null;
        var live = owner.edits();
        if (live == null || live.binding != binding || !live.identity.equals(identity)) return null;
        return HistoryWorld.actor(level, name, identity).equals(identity) && owner.edits() == live ? live : null;
    }

    public static boolean command(CommandSourceStack source, String identity, long binding,
                                  int slot, boolean redo, String cachedName) {
        var live = cachedName.isEmpty() ? lookup(source.getLevel(), identity, binding)
                : cached(source.getLevel(), cachedName, identity, binding);
        if (live == null || slot < 0 || slot >= live.edits.length) return false;
        var edit = live.edits[slot];
        if (edit == null || !(edit.getWorld() instanceof CoreMcWorld world) || world.getWorld() != source.getLevel()) {
            return false;
        }
        var actor = FabricAdapter.get().adaptCommandSource(source);
        var bag = actor instanceof Player player ? ((LocalSession) live.session).getBlockBag(player) : null;
        try {
            live.replay.apply(edit, bag, actor, !redo);
        } catch (EntityReplayFailure interrupted) {
            return false;
        }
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
        Archive archive;
        RuntimeException failure;

        Attempt(LiveEdits live, BlockBag bag, Actor actor, boolean redo, Function<World, EditSession> factory) {
            this.factory = factory;
            this.live = live;
            this.bag = bag;
            this.actor = actor;
            this.redo = redo;
        }
    }


    // Only this synchronous attempt owns the staged archive. The byte streams
    // and palette are bounded per edit, not per invocation.
    // Native history owns the mutable entity handles. The marker carries
    // no NBT, entity, player or world. A copied Change cannot be used to
    // run a previous occurrence after its owning session retired the slot.
    private static final class Entities implements Change {
        final long key;
        final int slot;
        final WeakReference<LiveEdits> live;
        final WeakReference<EditSession> edit;

        Entities(long key, int slot, LiveEdits live, EditSession edit) {
            this.key = key;
            this.slot = slot;
            this.live = new WeakReference<>(live);
            this.edit = new WeakReference<>(edit);
        }

        @Override public void undo(UndoContext context) { replay(false); }
        @Override public void redo(UndoContext context) { replay(true); }

        private void replay(boolean redo) {
            if (!HistoryBindings.entities(this, key, redo)) {
                throw new EntityReplayFailure();
            }
        }
    }

    public static ServerLevel entityWorld(Object raw, long key) {
        if (!(raw instanceof Entities marker) || marker.key != key || key <= 0) return null;
        var edit = marker.edit.get();
        if (edit == null || !(edit.getWorld() instanceof CoreMcWorld world)) return null;
        var level = world.getWorld();
        if (!level.getServer().isSameThread()) return null;
        var live = marker.live.get();
        if (live == null || live.session.edits() != live || marker.slot >= live.edits.length
                || live.edits[marker.slot] != edit) return null;
        return level;
    }

    private static final class EntityReplayFailure extends IllegalStateException {
        private static final long serialVersionUID = 1L;

        EntityReplayFailure() {
            super("Entity history needs its original session. Retry undo or redo.");
        }
    }

    private static final class Archive {
        final ServerPlayer player;
        final ServerLevel level;
        final int slot;
        final int blocks;
        final int total;
        final long entityKey;
        final TransferTags previous;
        final TransferTags current;
        final BiomeType[] biomes;
        EditSession draft;
        int next;

        Archive(Attempt request, ServerPlayer player, ServerLevel level, int slot, int blocks, int total,
                byte[] previous, byte[] current, String palette, long entityKey) throws IOException {
            this.entityKey = entityKey;
            this.player = player;
            this.level = level;
            this.slot = slot;
            this.blocks = blocks;
            this.total = total;
            this.previous = new TransferTags(previous);
            this.current = new TransferTags(current);
            if (palette.length() > 1 << 20) throw new IOException("Oversized biome palette");
            var names = palette.isEmpty() ? new String[0] : palette.split("\n", -1);
            if (names.length > 2 * (total - blocks)) throw new IOException("Invalid biome palette");
            biomes = new BiomeType[names.length];
            if (names.length != 0) {
                var registry = level.registryAccess().lookupOrThrow(Registries.BIOME);
                for (int i = 0; i < names.length; i++) {
                    var id = Identifier.tryParse(names[i]);
                    if (id == null || registry.getValue(id) == null) throw new IOException("Unknown biome");
                    biomes[i] = BiomeType.REGISTRY.get(names[i]);
                    if (biomes[i] == null) throw new IOException("Unknown biome type");
                }
            }
            draft = request.factory.apply(FabricAdapter.get().fromNativeWorld(level));
        }

        boolean append(int[] rows) throws IOException {
            var changes = draft.getChangeSet();
            for (int i = 0; i < rows.length; i += 5) {
                var point = BlockVector3.at(rows[i], rows[i + 1], rows[i + 2]);
                int old = rows[i + 3];
                int value = rows[i + 4];
                if (next < blocks) {
                    var before = BlockStateIdAccess.getBlockStateById(old);
                    var after = BlockStateIdAccess.getBlockStateById(value);
                    if (before == null || after == null) return false;
                    changes.add(new BlockChange(point, previous.block(next, before), current.block(next, after)));
                } else {
                    if (old < 0 || old >= biomes.length || value < 0 || value >= biomes.length) return false;
                    changes.add(new BiomeChange3D(point, biomes[old], biomes[value]));
                }
                next++;
            }
            return true;
        }

        void close() {
            var edit = draft;
            draft = null;
            if (edit != null) edit.close();
        }
    }

    public static boolean materialize(Object raw, String dimension, long instance, int slot, int[] rows,
                                      int blocks, int offset, int total, byte[] previous, byte[] current,
                                      String palette, long entityKey) {
        if (entityKey < 0 || total < 0 || total == 0 && entityKey == 0 || total > 4 * 65_536 || blocks < 0 || blocks > total || slot < 0
                || offset < 0 || offset >= Math.max(1, total) || rows.length != 5 * Math.min(total - offset, 65_536)
                || Thread.currentThread().isInterrupted()) return false;
        var request = (Attempt) raw;
        var live = request.live;
        if (live.session.edits() != live) return false;
        var player = live.session.historyPlayer();
        var server = player.level().getServer();
        var key = ResourceKey.create(Registries.DIMENSION, Identifier.parse(dimension));
        var level = server.getLevel(key);
        if (level == null || HistoryWorld.identify(level) != instance) return false;
        try {
            if (offset == 0) {
                if (request.archive != null) return false;
                request.archive = new Archive(request, player, level, slot, blocks, total, previous, current, palette, entityKey);
            } else if (previous != null || current != null || !palette.isEmpty()) {
                return false;
            }
            var archive = request.archive;
            if (archive == null || archive.draft == null || archive.slot != slot || archive.level != level
                    || archive.entityKey != entityKey || archive.player != player
                    || archive.blocks != blocks || archive.total != total
                    || archive.next != offset || !archive.append(rows)) return false;
            if (archive.next != total) return true;
            archive.previous.finish();
            archive.current.finish();
            var edit = archive.draft;
            if (entityKey != 0) edit.getChangeSet().add(new Entities(entityKey, slot, live, edit));
            archive.close();
            if (Thread.currentThread().isInterrupted() || live.session.edits() != live
                    || live.session.historyPlayer() != player || server.getLevel(key) != level) return false;
            live.store(slot, edit);
            return true;
        } catch (IOException malformed) {
            return false;
        }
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
        int status;
        try {
            status = HistoryBindings.step(request, identity, binding, redo);
        } finally {
            if (request.archive != null) request.archive.close();
        }
        if (request.failure != null) throw request.failure;
        if (status == -2) throw new UnsupportedOperationException("Use the history command for a native edit");
        if (status < 0) throw new IllegalStateException("The history entry is unavailable");
        return request.edit;
    }
}
