// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.transform.AffineTransform;
import com.sk89q.worldedit.math.transform.Identity;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.session.ClipboardHolder;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.biome.BiomeTypes;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockTypes;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.HashMap;
import java.util.function.BiConsumer;
import java.util.function.Function;
import java.util.function.ToLongFunction;

/** A single actor's JVM alias. Neither the backing array nor Java objects cross the ABI. */
public final class ClipboardLink {
    public interface Owner {
        boolean synchronizeClipboard(long generation, boolean after);
    }

    private static final int LIMIT = 1 << 20;
    private static final int[] EMPTY = new int[0];
    private static Function<BlockArrayClipboard, BaseBlock[]> states;
    private static Function<BlockArrayClipboard, BiomeType[]> biomes;
    private static BiConsumer<BlockArrayClipboard, BiomeType[]> populate;
    private static ToLongFunction<BlockArrayClipboard> revision;
    private static ToLongFunction<BlockArrayClipboard> entityRevision;
    private static BiConsumer<BlockArrayClipboard, int[]> track;

    /** Installed once by BlockArrayClipboard to keep its storage private to this adapter. */
    public static synchronized void bind(Function<BlockArrayClipboard, BaseBlock[]> storage,
                                         Function<BlockArrayClipboard, BiomeType[]> regions,
                                         BiConsumer<BlockArrayClipboard, BiomeType[]> put,
                                         ToLongFunction<BlockArrayClipboard> changes,
                                         ToLongFunction<BlockArrayClipboard> entityChanges,
                                         BiConsumer<BlockArrayClipboard, int[]> trackEdits) {
        if (states != null) throw new IllegalStateException("Clipboard adapter already installed");
        states = storage;
        biomes = regions;
        populate = put;
        revision = changes;
        entityRevision = entityChanges;
        track = trackEdits;
    }

    private final byte[] identity;
    private ClipboardHolder alias;
    private long generation;
    private long observed;
    private long observedEntities;
    private int[] edits;
    private Transform transform;
    private boolean serializing;
    private boolean retired;

    public void retire() {
        retired = true;
        watch(0, null);
    }

    public ClipboardLink(byte[] identity) {
        this.identity = identity.clone();
    }

    private static UnsupportedOperationException unsupported() {
        return new UnsupportedOperationException("Unsupported live clipboard payload, size or transform");
    }

    private static AffineTransform affine(double[] matrix) {
        return new AffineTransform(matrix[0], matrix[1], matrix[2], matrix[3],
                matrix[4], matrix[5], matrix[6], matrix[7], matrix[8], matrix[9], matrix[10], matrix[11]);
    }

    private static BlockVector3 point(int[] fields, int i) {
        return BlockVector3.at(fields[i], fields[i + 1], fields[i + 2]);
    }

    private void watch(long version, ClipboardHolder holder) {
        if (holder == null || alias == null || alias.getClipboard() != holder.getClipboard()) edits = null;
        generation = version;
        alias = holder;
        transform = holder == null ? null : holder.getTransform();
        var copy = holder == null ? null : (BlockArrayClipboard) holder.getClipboard();
        observed = copy == null ? 0 : revision.applyAsLong(copy);
        observedEntities = copy == null ? 0 : entityRevision.applyAsLong(copy);
    }

    public ClipboardHolder current() {
        int[] header = new int[14];
        double[] matrix = new double[12];
        long version = SessionClipboards.describe(identity, header, matrix);
        if (version == -1) throw new IllegalStateException("Clipboard is in use");
        if (version == 0) watch(0, null);
        if (version == generation) return alias;
        if (version < 0 || header[9] < 1 || header[9] > LIMIT) throw unsupported();
        if (header[10] < 0 || header[10] > LIMIT || header[11] < 0 || header[11] > 4 * LIMIT) throw unsupported();
        int[] ids = new int[header[9] * (header[10] == 0 ? 1 : 2)];
        byte[] palette = new byte[header[10]];
        if (header[12] < 0 || header[12] > 4 * LIMIT) throw unsupported();
        byte[] tags = new byte[header[11] + header[12]];
        if (SessionClipboards.download(identity, version, ids, palette, tags) != ids.length) {
            throw new IllegalStateException("Clipboard changed during transfer");
        }
        var region = new CuboidRegion(point(header, 0), point(header, 3));
        var copy = new BlockArrayClipboard(region);
        copy.setOrigin(point(header, 6));
        try {
            var entities = new TransferTags(tags, 0, header[11]);
            var data = states.apply(copy);
            var state = BlockStateIdAccess.getBlockStateById(ids[0]);
            for (int i = 0; i < data.length; i++) {
                if (i != 0 && ids[i] != ids[i - 1]) state = BlockStateIdAccess.getBlockStateById(ids[i]);
                if (state == null) throw unsupported();
                data[i] = entities.block(i, state);
            }
            entities.finish();
            if (header[12] != 0) ClipboardRecords.read(copy, tags, header[11]);
            if (palette.length != 0) populate.accept(copy, restoreBiomes(palette, ids, data.length));
        } catch (IOException failure) {
            throw new IllegalStateException("Invalid clipboard metadata", failure);
        }
        var holder = new ClipboardHolder(copy);
        var orientation = affine(matrix);
        if (!orientation.isIdentity()) holder.setTransform(orientation);
        watch(version, holder);
        if (header[13] != 0) {
            edits = new int[(header[9] + 31) >>> 5];
            track.accept(copy, edits);
        }
        return holder;
    }

    private static BiomeType[] restoreBiomes(byte[] palette, int[] ids, int size) {
        var keys = new String(palette, StandardCharsets.UTF_8).split("\n");
        var types = new BiomeType[keys.length];
        for (int i = 0; i < keys.length; i++) {
            types[i] = BiomeTypes.get(keys[i]);
            if (types[i] == null) throw unsupported();
        }
        var cells = new BiomeType[size];
        for (int i = 0; i < size; i++) cells[i] = types[ids[size + i]];
        return cells;
    }

    private static byte[] palette(BiomeType[] cells, int[] ids) {
        if (cells == null) return new byte[0];
        var slots = new HashMap<BiomeType, Integer>();
        var keys = new StringBuilder();
        for (int i = 0; i < cells.length; i++) {
            var biome = cells[i] == null ? BiomeTypes.OCEAN : cells[i];
            if (biome == null) throw unsupported();
            Integer slot = slots.get(biome);
            if (slot == null) {
                String key = biome.id();
                if (key == null || !StandardCharsets.US_ASCII.newEncoder().canEncode(key)
                        || key.length() >= LIMIT - keys.length() || key.indexOf('\n') >= 0
                        || slots.size() >= 65536 || !biome.equals(BiomeTypes.get(key))) throw unsupported();
                slot = slots.size();
                slots.put(biome, slot);
                keys.append(key).append('\n');
            }
            ids[cells.length + i] = slot;
        }
        return keys.toString().getBytes(StandardCharsets.UTF_8);
    }

    private void upload(ClipboardHolder holder, long expected) {
        if (retired || serializing) throw new IllegalStateException("Clipboard no longer available");
        serializing = true;
        try {
            serialize(holder, expected);
        } finally {
            serializing = false;
        }
    }

    private void serialize(ClipboardHolder holder, long expected) {
        if (holder.getClass() != ClipboardHolder.class
                || holder.getClipboard().getClass() != BlockArrayClipboard.class) throw unsupported();
        var copy = (BlockArrayClipboard) holder.getClipboard();
        if (copy.getRegion().getClass() != CuboidRegion.class) throw unsupported();
        var region = (CuboidRegion) copy.getRegion();
        var data = states.apply(copy);
        if (data.length == 0 || data.length > LIMIT) throw unsupported();
        var input = holder.getTransform();
        var value = input;
        if (value.getClass() == Identity.class) value = new AffineTransform();
        if (!(value instanceof AffineTransform orientation)) throw unsupported();
        // Only a command refresh can skip the cells. An explicit replacement,
        // an origin change or any block, biome or entity edit still needs upload.
        if (expected > 0 && holder == alias && expected == generation
                && revision.applyAsLong(copy) == observed
                && entityRevision.applyAsLong(copy) == observedEntities) {
            finishUpload(SessionClipboards.orient(identity, expected, orientation.coefficients()), holder, null);
            return;
        }
        int[] ids = new int[data.length * (copy.hasBiomes() ? 2 : 1)];
        byte[] keys = palette(biomes.apply(copy), ids);
        TransferWriter writer = new TransferWriter();
        long stamp = revision.applyAsLong(copy);
        boolean same = alias != null && alias.getClipboard() == copy;
        if (same) expected = generation;
        int[] changes = same ? edits : null;
        for (int i = 0; i < data.length; i++) {
            var block = data[i];
            if (block != null && block.getClass() != BaseBlock.class) throw unsupported();
            // Rust keeps the unedited modern payload and its export-only
            // original together. Don't send either back through a codec.
            if (block != null && block.getNbtReference() != null
                    && (changes == null || (changes[i >>> 5] & (1 << (i & 31))) != 0)) {
                try {
                    writer.block(i, block);
                } catch (IOException failure) {
                    throw new UnsupportedOperationException("Invalid clipboard block entity", failure);
                }
            }
            if (i != 0 && data[i] == data[i - 1]) {
                ids[i] = ids[i - 1];
                continue;
            }
            var state = block == null ? BlockTypes.AIR.getDefaultState() : block.toImmutableState();
            int id = BlockStateIdAccess.getBlockStateId(state);
            if (id < 0 || BlockStateIdAccess.getBlockStateById(id) != state) throw unsupported();
            ids[i] = id;
        }
        var a = region.getPos1();
        var b = region.getPos2();
        var origin = copy.getOrigin();
        if (origin == null) throw unsupported();
        // Retain native provenance only for unchanged records on this exact alias.
        int split;
        if (same && entityRevision.applyAsLong(copy) == observedEntities) {
            split = -1;
        } else {
            try {
                split = writer.entities(copy.getEntities());
            } catch (IOException failure) {
                throw new UnsupportedOperationException("Invalid clipboard entity", failure);
            }
        }
        int[] fields = {a.x(), a.y(), a.z(), b.x(), b.y(), b.z(), origin.x(), origin.y(), origin.z(), split};
        if (retired || revision.applyAsLong(copy) != stamp || holder.getTransform() != input) {
            throw new IllegalStateException("Clipboard changed during serialization");
        }
        if (changes != null) {
            int prefix = fields.length;
            fields = Arrays.copyOf(fields, prefix + changes.length);
            System.arraycopy(changes, 0, fields, prefix, changes.length);
        }
        long version = SessionClipboards.upload(identity, expected, fields, orientation.coefficients(),
                ids, keys, writer.finish());
        finishUpload(version, holder, changes);
    }

    private void finishUpload(long version, ClipboardHolder holder, int[] changes) {
        if (version == -1) throw new IllegalStateException("Clipboard is in use or has been replaced");
        if (version <= 0) throw unsupported();
        if (changes != null) Arrays.fill(changes, 0);
        watch(version, holder);
    }

    public void replace(ClipboardHolder holder) {
        if (retired || serializing) throw new IllegalStateException("Clipboard no longer available");
        if (holder != null) {
            upload(holder, 0);
        } else {
            if (SessionClipboards.upload(identity, 0, EMPTY, new double[0], EMPTY, new byte[0], new byte[0]) != 0) {
                throw new IllegalStateException("Clipboard is in use");
            }
            watch(0, null);
        }
    }

    public ClipboardHolder alias() { return alias; }

    public boolean synchronize(long version, boolean after) {
        if (retired || serializing) throw new IllegalStateException("Clipboard no longer available");
        if (after && version == -generation) {
            watch(0, null);
            return true;
        }
        // A failed JVM projection has no local edits to contribute.
        if (generation != version || alias == null) return !after;
        if (after) {
            double[] matrix = new double[12];
            if (SessionClipboards.describe(identity, new int[14], matrix) != version) return false;
            transform = affine(matrix);
            alias.setTransform(transform);
        } else if (alias.getTransform() != transform
                || observed != revision.applyAsLong((BlockArrayClipboard) alias.getClipboard())) {
            try {
                upload(alias, version);
            } catch (UnsupportedOperationException unsupported) {
                // Preserve the plugin's copy and fence off the stale native copy.
                return false;
            }
        }
        return true;
    }
}
