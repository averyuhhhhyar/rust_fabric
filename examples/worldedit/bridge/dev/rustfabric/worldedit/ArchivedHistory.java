// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.history.change.BiomeChange3D;
import com.sk89q.worldedit.history.change.BlockChange;
import com.sk89q.worldedit.history.change.Change;
import com.sk89q.worldedit.history.changeset.BlockOptimizedHistory;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import it.unimi.dsi.fastutil.ints.Int2ObjectOpenHashMap;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Objects;
import java.util.stream.IntStream;

/** Immutable native prefix, with ordinary edits appended by holders of the returned session. */
public final class ArchivedHistory extends BlockOptimizedHistory {
    static final int PAGE = 65_536;
    static final int STRIDE = 7;
    static final int LIMIT = PAGE * 16;
    private final Int2ObjectOpenHashMap<BlockState> states = new Int2ObjectOpenHashMap<>();
    private final Int2ObjectOpenHashMap<BaseBlock> tagged = new Int2ObjectOpenHashMap<>();
    private final HashMap<BlockVector3, BaseBlock> latest = new HashMap<>();
    private final LinkedHashMap<BlockVector3, BaseBlock> initial = new LinkedHashMap<>();
    private final List<BlockVector3> appended = new ArrayList<>();
    private int[][] pages;
    private BiomeType[] biomes;
    private int blocks;
    private int total;
    private int distinct;

    void begin(int count, int blockCount, BiomeType[] palette) {
        if (pages != null || count < 0 || count > LIMIT || blockCount < 0 || blockCount > count) {
            throw new IllegalArgumentException("Invalid history bounds");
        }
        blocks = blockCount;
        total = count;
        biomes = palette;
        pages = new int[(count + PAGE - 1) / PAGE][];
    }

    private boolean capture(int row, int side, int id, TransferTags tags) throws IOException {
        var state = states.get(id);
        if (state == null) {
            state = BlockStateIdAccess.getBlockStateById(id);
            if (state == null) return false;
            states.put(id, state);
        }
        var value = tags.block(row, state);
        if (value.getNbtReference() != null) tagged.put(row * 2 + side, value);
        return true;
    }

    // The sender creates a fresh primitive array for each page. Retain it
    // directly. Neither the sender nor observers can mutate a received page.
    boolean receive(int offset, int[] data, TransferTags before, TransferTags after) throws IOException {
        if (offset < 0 || offset % PAGE != 0 || offset >= Math.max(1, total)
                || data.length != STRIDE * Math.min(total - offset, PAGE)) return false;
        if (total == 0) return true;
        if (pages[offset / PAGE] != null) return false;
        int row = offset;
        for (int i = 0; i < data.length; i += STRIDE, row++) {
            int old = data[i + 3], value = data[i + 4];
            if (row < blocks) {
                if (!capture(row, 0, old, before) || !capture(row, 1, value, after)) return false;
            } else if (old < 0 || old >= biomes.length || value < 0 || value >= biomes.length) {
                return false;
            }
        }
        pages[offset / PAGE] = data;
        return true;
    }

    private int get(int row, int field) {
        return pages[row / PAGE][row % PAGE * STRIDE + field];
    }

    private BlockVector3 position(int row) {
        return BlockVector3.at(get(row, 0), get(row, 1), get(row, 2));
    }

    private int compare(int row, int x, int y, int z) {
        int order = Integer.compare(get(row, 1), y);
        if (order == 0) order = Integer.compare(get(row, 2), z);
        return order != 0 ? order : Integer.compare(get(row, 0), x);
    }

    // Rust sorts by Y/Z/X and then by original occurrence. Check the
    // permutation, final links and first-write flags before publication.
    boolean complete() {
        for (var page : pages) if (page == null) return false;
        int previous = -1, end = -1, unique = 0;
        for (int i = 0; i < blocks; i++) {
            int row = get(i, 6);
            if (row < 0 || row >= blocks) return false;
            int order = i == 0 ? -1 : compare(previous, get(row, 0), get(row, 1), get(row, 2));
            int link = get(row, 5);
            if (order < 0) {
                if (end != previous || link < row || link >= blocks) return false;
                end = link;
                unique++;
            } else if (order > 0 || row <= previous || link != ~end) {
                return false;
            }
            previous = row;
        }
        distinct = unique;
        return end == previous;
    }

    private boolean contains(BlockVector3 point) {
        int low = 0, high = blocks;
        while (low < high) {
            int mid = (low + high) >>> 1;
            int order = compare(get(mid, 6), point.x(), point.y(), point.z());
            if (order == 0) return true;
            if (order < 0) low = mid + 1;
            else high = mid;
        }
        return false;
    }

    @Override public void add(Change change) {
        Objects.requireNonNull(change);
        if (!isRecordingChanges()) return;
        if (change instanceof BlockChange block) {
            var point = block.position();
            if (latest.put(point, block.current()) == null && !contains(point)) {
                initial.put(point, block.previous());
            }
            appended.add(point);
        } else {
            super.add(change);
        }
    }

    @Override public int size() {
        return super.size() + total - blocks + distinct + initial.size();
    }

    private Change biome(int row) {
        return new BiomeChange3D(position(row), biomes[get(row, 3)], biomes[get(row, 4)]);
    }

    private Change block(int row, boolean forward) {
        var point = position(row);
        BaseBlock value = forward && !latest.isEmpty() ? latest.get(point) : null;
        if (value == null) {
            int link = get(row, 5);
            int source = forward ? (link < 0 ? ~link : link) : row;
            int side = forward ? 1 : 0;
            value = tagged.get(2 * source + side);
            if (value == null) value = states.get(get(source, 3 + side)).toBaseBlock();
        }
        return new BlockChange(point, value, value);
    }

    private static Iterator<Change> append(Iterator<Change> first, Iterator<Change> second) {
        return new Iterator<>() {
            @Override public boolean hasNext() { return first.hasNext() || second.hasNext(); }
            @Override public Change next() { return first.hasNext() ? first.next() : second.next(); }
        };
    }

    @Override public Iterator<Change> forwardIterator() {
        var climate = IntStream.range(blocks, total).mapToObj(this::biome).iterator();
        var writes = IntStream.range(0, blocks).mapToObj(i -> block(i, true)).iterator();
        var extras = appended.stream().<Change>map(p -> new BlockChange(p, latest.get(p), latest.get(p))).iterator();
        return append(append(climate, super.forwardIterator()), append(writes, extras));
    }

    @Override public Iterator<Change> backwardIterator() {
        var climate = IntStream.range(0, total - blocks).mapToObj(i -> biome(total - 1 - i)).iterator();
        var extras = initial.reversed().entrySet().stream()
                .<Change>map(e -> new BlockChange(e.getKey(), e.getValue(), e.getValue())).iterator();
        var writes = IntStream.range(0, blocks).map(i -> blocks - 1 - i)
                .filter(i -> get(i, 5) >= 0).mapToObj(i -> block(i, false)).iterator();
        return append(append(super.backwardIterator(), climate), append(extras, writes));
    }
}
