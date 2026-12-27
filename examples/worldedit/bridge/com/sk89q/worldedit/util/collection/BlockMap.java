// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.collection;

import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import dev.rustfabric.worldedit.BlockMapIndex;
import it.unimi.dsi.fastutil.ints.Int2IntOpenHashMap;
import it.unimi.dsi.fastutil.ints.Int2ObjectOpenHashMap;
import it.unimi.dsi.fastutil.ints.IntIterator;
import it.unimi.dsi.fastutil.ints.IntIterators;
import it.unimi.dsi.fastutil.longs.Long2ObjectMap;
import it.unimi.dsi.fastutil.longs.Long2ObjectOpenHashMap;
import java.util.AbstractCollection;
import java.util.AbstractMap;
import java.util.AbstractSet;
import java.util.Collection;
import java.util.Iterator;
import java.util.Map;
import java.util.Set;
import java.util.function.BiConsumer;
import java.util.function.BiFunction;
import java.util.function.Function;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;

/**
 * Rust supplies WorldEdit's group and cell identities. Values, callback objects
 * and live collection views stay in Java. The game's primitive tables preserve
 * traversal order without keeping native handles or JNI global references.
 */
public class BlockMap<V> extends AbstractMap<BlockVector3, V> {
    private enum Layout { STANDARD, COPY, BLOCKS }

    public static <V> BlockMap<V> create() {
        return new BlockMap<>(Layout.STANDARD);
    }

    public static BlockMap<BaseBlock> createForBaseBlock() {
        return new BlockMap<>(Layout.BLOCKS);
    }

    public static <V> BlockMap<V> copyOf(Map<? extends BlockVector3, ? extends V> source) {
        BlockMap<V> result = new BlockMap<>(Layout.COPY);
        result.putAll(source);
        return result;
    }

    private final Layout layout;
    private final Long2ObjectOpenHashMap<Cells> groups = new Long2ObjectOpenHashMap<>(4, 0.75f);
    private Set<Entry<BlockVector3, V>> entries;
    private Collection<V> values;

    private BlockMap(Layout layout) {
        this.layout = layout;
    }

    private static long group(BlockVector3 p) {
        return BlockMapIndex.group(p.x(), p.y(), p.z());
    }

    private static int cell(BlockVector3 p) {
        return BlockMapIndex.inner(p.x(), p.y(), p.z());
    }

    private static BlockVector3 key(long group, int cell) {
        long pair = BlockMapIndex.column(group, cell);
        return BlockVector3.at((int) pair, BlockMapIndex.height(group, cell), (int) (pair >>> 32));
    }

    // Only plain registered blocks have stable IDs for this platform. JVM
    // values with NBT must retain their identity and lazy reference.
    private static int stateId(Object value) {
        BaseBlock block = (BaseBlock) value;
        return block.getNbtReference() == null
            ? BlockStateIdAccess.getBlockStateId(block.toImmutableState())
            : BlockStateIdAccess.invalidId();
    }

    // Only createForBaseBlock constructs the numeric partition. Resolve at
    // access time so clearing/replacing the platform cannot expose stale objects.
    @SuppressWarnings("unchecked")
    private V resolve(int id) {
        if (!BlockStateIdAccess.isValidInternalId(id)) return null;
        var state = BlockStateIdAccess.getBlockStateById(id);
        if (state == null) throw new IllegalStateException("No state for ID " + id);
        return (V) state.toBaseBlock();
    }

    private final class Cells {
        private final Int2IntOpenHashMap ids;
        private final Int2ObjectOpenHashMap<V> objects;

        Cells() {
            objects = switch (layout) {
                case STANDARD -> new Int2ObjectOpenHashMap<>(64, 0.9f);
                case COPY -> new Int2ObjectOpenHashMap<>();
                case BLOCKS -> new Int2ObjectOpenHashMap<>(1, 0.75f);
            };
            ids = layout == Layout.BLOCKS ? new Int2IntOpenHashMap(64, 0.9f) : null;
            if (ids != null) ids.defaultReturnValue(BlockStateIdAccess.invalidId());
        }

        private V get(int cell, V fallback) {
            if (ids != null) {
                int id = ids.get(cell);
                if (BlockStateIdAccess.isValidInternalId(id)) return resolve(id);
            }
            return objects.getOrDefault(cell, fallback);
        }

        private boolean contains(int cell) {
            return (ids != null && ids.containsKey(cell)) || objects.containsKey(cell);
        }

        private V put(int cell, V value) {
            if (ids == null) return objects.put(cell, value);
            int id = stateId(value);
            if (BlockStateIdAccess.isValidInternalId(id)) {
                int previous = ids.put(cell, id);
                return BlockStateIdAccess.isValidInternalId(previous) ? resolve(previous) : objects.remove(cell);
            }
            V previous = objects.put(cell, value);
            return previous != null ? previous : resolve(ids.remove(cell));
        }

        private V remove(int cell) {
            if (ids != null) {
                int id = ids.remove(cell);
                if (BlockStateIdAccess.isValidInternalId(id)) return resolve(id);
            }
            return objects.remove(cell);
        }

        private int size() {
            return objects.size() + (ids == null ? 0 : ids.size());
        }

        private IntIterator iterator() {
            var refs = objects.keySet().iterator();
            return ids == null ? refs : IntIterators.concat(ids.keySet().iterator(), refs);
        }

        private Stream<V> values() {
            Stream<V> refs = objects.values().stream();
            if (ids == null) return refs;
            return Stream.concat(StreamSupport.intStream(ids.values().spliterator(), false)
                .mapToObj(BlockMap.this::resolve), refs);
        }

        private void replace(long group, BiFunction<? super BlockVector3, ? super V, ? extends V> fn) {
            // Each pass removes through its own iterator. As in WorldEdit,
            // values moved from IDs to objects participate in the second pass.
            if (ids == null) {
                objects.replaceAll((cell, value) -> fn.apply(key(group, cell), value));
                return;
            }
            var it = ids.int2IntEntrySet().fastIterator();
            while (it.hasNext()) {
                var entry = it.next();
                int cell = entry.getIntKey();
                V value = fn.apply(key(group, cell), resolve(entry.getIntValue()));
                int id = stateId(value);
                if (BlockStateIdAccess.isValidInternalId(id)) {
                    entry.setValue(id);
                } else {
                    objects.put(cell, value);
                    it.remove();
                }
            }
            var refs = objects.int2ObjectEntrySet().fastIterator();
            while (refs.hasNext()) {
                var entry = refs.next();
                int cell = entry.getIntKey();
                V value = fn.apply(key(group, cell), entry.getValue());
                int id = stateId(value);
                if (BlockStateIdAccess.isValidInternalId(id)) {
                    ids.put(cell, id);
                    refs.remove();
                } else {
                    entry.setValue(value);
                }
            }
        }
    }

    @Override public int size() {
        return groups.values().stream().mapToInt(Cells::size).sum();
    }

    @Override public void clear() {
        groups.clear();
    }

    @Override public V get(Object key) {
        return getOrDefault(key, null);
    }

    @Override public V getOrDefault(Object key, V fallback) {
        BlockVector3 point = (BlockVector3) key;
        Cells cells = groups.get(group(point));
        if (cells == null) return fallback;
        int index = cell(point);
        return cells.get(index, fallback);
    }

    @Override public boolean containsKey(Object key) {
        BlockVector3 point = (BlockVector3) key;
        Cells cells = groups.get(group(point));
        if (cells == null) return false;
        int index = cell(point);
        return cells.contains(index);
    }

    @Override public boolean containsValue(Object value) {
        if (layout == Layout.BLOCKS && !groups.isEmpty()) {
            int id = stateId(value);
            if (BlockStateIdAccess.isValidInternalId(id)) {
                return groups.values().stream().anyMatch(cells -> cells.ids.containsValue(id));
            }
        }
        return groups.values().stream().anyMatch(cells -> cells.objects.containsValue(value));
    }

    @Override public V put(BlockVector3 key, V value) {
        return put(group(key), cell(key), value);
    }

    private V put(long group, int cell, V value) {
        Cells cells = groups.get(group);
        if (cells != null) return cells.put(cell, value);
        Cells fresh = new Cells();
        fresh.put(cell, value);
        groups.put(group, fresh);
        return null;
    }

    @Override public void putAll(Map<? extends BlockVector3, ? extends V> source) {
        if (source == this) return;
        if (!(source instanceof BlockMap<?>)) {
            super.putAll(source);
            return;
        }
        // The source type bounds its values by V. Only read from this view.
        @SuppressWarnings("unchecked")
        var other = (BlockMap<? extends V>) source;
        // fastutil sizes a bulk copy up front. Reinserting reconstructed
        // vectors one by one changes collision order, even for copyOf.
        for (var entry : other.groups.long2ObjectEntrySet()) {
            var from = entry.getValue();
            long group = entry.getLongKey();
            Cells target = groups.get(group);
            if (target == null) target = new Cells();
            if (layout != Layout.BLOCKS && other.layout != Layout.BLOCKS) {
                target.objects.putAll(from.objects);
            } else {
                if (layout != Layout.BLOCKS) target.objects.ensureCapacity(target.size() + from.size());
                var it = from.iterator();
                while (it.hasNext()) {
                    int cell = it.nextInt();
                    target.put(cell, from.get(cell, null));
                }
            }
            if (target.size() != 0) groups.put(group, target);
        }
    }

    @Override public V remove(Object key) {
        BlockVector3 point = (BlockVector3) key;
        long group = group(point);
        Cells cells = groups.get(group);
        if (cells == null) return null;
        int index = cell(point);
        V previous = cells.remove(index);
        if (cells.size() == 0) groups.remove(group);
        return previous;
    }

    // These methods are direct declarations on the original class.
    @Override public boolean remove(Object key, Object value) {
        return super.remove(key, value);
    }

    @Override public void forEach(BiConsumer<? super BlockVector3, ? super V> action) {
        groups.forEach((group, cells) -> {
            if (cells.ids != null) {
                cells.ids.forEach((cell, id) -> action.accept(key(group, cell), resolve(id)));
            }
            cells.objects.forEach((cell, value) -> action.accept(key(group, cell), value));
        });
    }

    @Override public boolean equals(Object other) {
        return super.equals(other);
    }

    @Override public int hashCode() {
        return super.hashCode();
    }

    // Keep the concrete BlockVector3 descriptors as well as Map's erased
    // bridges. A present generic null is a mapping in fastutil.
    @Override public V putIfAbsent(BlockVector3 key, V value) {
        long group = group(key);
        int index = cell(key);
        Cells cells = groups.get(group);
        if (cells != null && cells.contains(index)) return cells.get(index, null);
        return put(group, index, value);
    }

    @Override public void replaceAll(BiFunction<? super BlockVector3, ? super V, ? extends V> fn) {
        groups.forEach((group, cells) -> cells.replace(group, fn));
    }

    @Override public V replace(BlockVector3 key, V value) {
        return super.replace(key, value);
    }

    @Override public boolean replace(BlockVector3 key, V oldValue, V newValue) {
        return super.replace(key, oldValue, newValue);
    }

    @Override public V computeIfAbsent(BlockVector3 key, Function<? super BlockVector3, ? extends V> fn) {
        long group = group(key);
        int index = cell(key);
        Cells cells = groups.get(group);
        if (cells != null && cells.contains(index)) return cells.get(index, null);
        V value = fn.apply(key);
        put(group, index, value);
        return value;
    }

    @Override public V computeIfPresent(BlockVector3 key,
            BiFunction<? super BlockVector3, ? super V, ? extends V> fn) {
        return super.computeIfPresent(key, fn);
    }

    @Override public V compute(BlockVector3 key, BiFunction<? super BlockVector3, ? super V, ? extends V> fn) {
        return super.compute(key, fn);
    }

    @Override public V merge(BlockVector3 key, V value, BiFunction<? super V, ? super V, ? extends V> fn) {
        return super.merge(key, value, fn);
    }

    @Override public Set<Entry<BlockVector3, V>> entrySet() {
        if (entries == null) entries = new Entries();
        return entries;
    }

    @Override public Collection<V> values() {
        if (values == null) values = new Values();
        return values;
    }

    private final class Values extends AbstractCollection<V> {
        @Override public int size() { return BlockMap.this.size(); }

        @Override public Iterator<V> iterator() {
            return groups.values().stream().flatMap(Cells::values).iterator();
        }
    }

    private final class Entries extends AbstractSet<Entry<BlockVector3, V>> {
        @Override public int size() { return BlockMap.this.size(); }
        @Override public Iterator<Entry<BlockVector3, V>> iterator() { return new Cursor(); }
    }

    private final class Cursor implements Iterator<Entry<BlockVector3, V>> {
        private final Iterator<Long2ObjectMap.Entry<Cells>> outer = groups.long2ObjectEntrySet().fastIterator();
        private IntIterator inner = IntIterators.EMPTY_ITERATOR;
        private Long2ObjectMap.Entry<Cells> current;

        @Override public boolean hasNext() {
            return inner.hasNext() || outer.hasNext();
        }

        @Override public Entry<BlockVector3, V> next() {
            if (!inner.hasNext()) {
                current = outer.next();
                inner = current.getValue().iterator();
            }
            // The fast iterator reuses its outer entry object.
            long group = current.getLongKey();
            int index = inner.nextInt();
            return new SimpleEntry<>(key(group, index), current.getValue().get(index, null)) {
                @Override public V setValue(V value) {
                    V previous = put(group, index, value);
                    super.setValue(value);
                    return previous;
                }
            };
        }

        @Override public void remove() {
            inner.remove();
            if (current.getValue().size() == 0) outer.remove();
        }
    }
}
