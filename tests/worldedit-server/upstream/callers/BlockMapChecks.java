// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.collection.BlockMap;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Map;
import org.enginehub.linbus.tree.LinCompoundTag;

public final class BlockMapChecks {
    private BlockMapChecks() {}

    private static void generic() {
        var map = BlockMap.<Object>create();
        var keys = map.keySet();
        var entries = map.entrySet();
        var values = map.values();
        var p = BlockVector3.at(-1, Integer.MIN_VALUE, 33_554_431);
        var alias = BlockVector3.at(67_108_863, Integer.MIN_VALUE, -33_554_433);
        var first = new Object();
        var next = new Object();
        map.put(p, first);
        assert map.get(alias) == first;
        var entry = entries.iterator().next();
        assert entry.getKey().equals(p) && entry.setValue(next) == first;
        assert map.get(p) == next && values.contains(next);
        assert map.computeIfPresent(alias, (k, v) -> {
            assert k == alias && v == next;
            return null;
        }) == null;
        assert keys.isEmpty() && entries.isEmpty() && values.isEmpty();
        System.out.println("RF_RESULT aliases " + entry.getKey());

        assert map.computeIfAbsent(p, k -> null) == null;
        assert keys.contains(alias);
        assert map.putIfAbsent(alias, first) == null && map.get(p) == null;
        assert map.merge(alias, next, (a, b) -> first) == next;
        assert map.remove(p, next);
        try {
            map.get("invalid");
            throw new AssertionError();
        } catch (ClassCastException expected) {
            System.out.println("RF_RESULT nullable " + expected.getClass().getSimpleName());
        }

        // Collision order depends on sizing each group before a bulk copy.
        for (int i = 0; i < 256; i++) {
            map.put(BlockVector3.at(i / 40 * 100 + i % 40, -255 + i % 40, i % 40), i);
        }
        var copy = BlockMap.copyOf(map);
        var target = BlockMap.create();
        target.putAll(map);
        assert copy.equals(map) : "copyOf lost entries";
        assert target.equals(copy) : "putAll lost entries";
        assert target.hashCode() == map.hashCode() : "putAll changed map hash";
        var order = new ArrayList<>();
        map.forEach((k, v) -> order.add(v));
        // Observe the traversal orders separately. A values view need not
        // traverse in the same order as forEach.
        assert order.size() == 256 : order.size();
        assert new HashSet<>(order).equals(new HashSet<>(values)) : "forEach changed membership";
        System.out.println("RF_RESULT order " + order.hashCode() + " " + Arrays.hashCode(values.toArray()) + " "
            + Arrays.hashCode(copy.values().toArray()) + " " + Arrays.hashCode(target.values().toArray()));
    }

    private static void migrate(BaseBlock plain, BaseBlock other, int count) {
        var map = BlockMap.createForBaseBlock();
        for (int i = 0; i < count; i++) map.put(BlockVector3.at(i, 0, 0), i % 2 == 0 ? plain : other);
        int[] calls = {0};
        map.replaceAll((key, value) -> {
            calls[0]++;
            return value == plain ? other : plain;
        });
        // Entries moved from the numeric table participate in the object pass too.
        assert map.size() == count : map.size();
        assert map.values().stream().allMatch(block -> block == plain) : "unexpected partition after replaceAll";
        System.out.println("RF_RESULT migration " + count + " " + calls[0]);
    }

    private static void registry() throws ReflectiveOperationException {
        // Use WorldEdit's state constructor without bringing up a game platform.
        var constructor = BlockState.class.getDeclaredConstructor(BlockType.class, Map.class, int.class);
        constructor.setAccessible(true);
        var type = new BlockType("test:state");
        var a = constructor.newInstance(type, Map.of(), -1);
        var b = constructor.newInstance(type, Map.of(), -1);
        BlockStateIdAccess.register(a, 1001);
        var plain = a.toBaseBlock();
        var tagged = a.toBaseBlock(LinCompoundTag.builder().putString("test", "value").build());
        for (int count : new int[]{1, 2, 10, 65}) migrate(plain, tagged, count);

        var map = BlockMap.createForBaseBlock();
        for (int i = 0; i < 128; i++) {
            var key = BlockVector3.at(i, 0, 0);
            map.put(key, tagged);
            if (i % 2 == 0) assert map.put(key, plain) == tagged;
        }
        int removed = 0;
        for (var it = map.entrySet().iterator(); it.hasNext();) {
            var entry = it.next();
            assert map.get(entry.getKey()) == entry.getValue();
            it.remove();
            removed++;
        }
        assert removed == 128 && map.isEmpty();
        System.out.println("RF_RESULT removed " + removed);

        map.put(BlockVector3.ZERO, plain);
        BlockStateIdAccess.clear();
        try {
            map.get(BlockVector3.ZERO);
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println("RF_RESULT cleared " + expected.getMessage());
        }
        BlockStateIdAccess.register(b, 1001);
        assert map.get(BlockVector3.ZERO) == b.toBaseBlock();
        System.out.println("RF_RESULT rebound " + map.size());
    }

    public static void main(String[] args) throws ReflectiveOperationException {
        generic();
        try {
            registry();
        } finally {
            BlockStateIdAccess.clear();
        }
    }
}
