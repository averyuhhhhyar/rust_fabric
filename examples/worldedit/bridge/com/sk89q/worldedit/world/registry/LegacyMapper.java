// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.google.common.collect.HashMultimap;
import com.google.common.collect.Multimap;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.internal.Constants;
import com.sk89q.worldedit.internal.util.LogManagerCompat;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.DataFixer;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.item.ItemTypes;
import dev.rustfabric.worldedit.LegacyKeys;
import dev.rustfabric.worldedit.LegacyLiteral;
import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;

/** Platform-owned objects corresponding to the selected historical registry. */
public final class LegacyMapper {
    private static final LazyReference<LegacyMapper> INSTANCE = LazyReference.from(LegacyMapper::new);
    private static final int LIMIT = 8 << 20;
    private final Index<BlockState> blocks = new Index<>();
    private final Index<ItemType> items = new Index<>();

    private LegacyMapper() {
        var manager = WorldEdit.getInstance().getPlatformManager();
        var loader = manager.queryCapability(Capability.CONFIGURATION).getResourceLoader();
        try {
            var resource = loader.getResource(LegacyMapper.class, "legacy.json");
            if (resource == null) throw new IOException("Could not find legacy.json");
            byte[] json;
            try (var stream = resource.openStream()) {
                json = stream.readNBytes(LIMIT + 1);
            }
            if (json.length > LIMIT) throw new IOException("Legacy registry exceeds input limit");
            var rows = decode(json);
            var fixer = manager.queryCapability(Capability.WORLD_EDITING).getDataFixer();
            for (int n = rows.readInt(); n > 0; n--) {
                String key = read(rows);
                String value = read(rows);
                // A renamed block may still exist, so try the upgraded form first.
                BlockState state = fixer == null ? null : LegacyLiteral.parse(fixer.fixUp(
                    DataFixer.FixTypes.BLOCK_STATE, value, Constants.DATA_VERSION_MC_1_13_2));
                blocks.put(key, state == null ? LegacyLiteral.parse(value) : state);
            }
            for (int n = rows.readInt(); n > 0; n--) {
                String key = read(rows);
                String value = read(rows);
                ItemType item = ItemTypes.get(value);
                if (item == null && fixer != null) {
                    item = ItemTypes.get(fixer.fixUp(
                        DataFixer.FixTypes.ITEM_TYPE, value, Constants.DATA_VERSION_MC_1_13_2));
                }
                items.put(key, item);
            }
        } catch (IOException | RuntimeException failure) {
            // A platform error after resolution begins leaves previous rows available.
            LogManagerCompat.getLogger().warn("Failed to load the built-in legacy id registry", failure);
        }
    }

    private static DataInputStream decode(byte[] json) throws IOException {
        byte[] output = new byte[Math.min(LIMIT, Math.max(1024, json.length * 2))];
        int size = LegacyKeys.decode(json, output);
        if (size > output.length && size <= LIMIT) {
            output = new byte[size];
            size = LegacyKeys.decode(json, output);
        }
        if (size < 8 || size > output.length) throw new IOException("Invalid legacy registry");
        return new DataInputStream(new ByteArrayInputStream(output, 0, size));
    }

    private static String read(DataInputStream rows) throws IOException {
        int count = rows.readInt();
        if (count < 0 || count > rows.available()) throw new IOException("Invalid legacy registry string");
        return new String(rows.readNBytes(count), StandardCharsets.UTF_8);
    }

    private static final class Index<T> {
        private final Map<String, T> forward = new HashMap<>();
        // Guava's set traversal determines which of several historical aliases wins.
        private final Multimap<T, String> reverse = HashMultimap.create();

        void put(String key, T value) {
            if (value != null) {
                reverse.put(value, key);
                forward.put(key, value);
            }
        }

        int[] reverse(T value) {
            if (!reverse.containsKey(value)) return null;
            String key = reverse.get(value).iterator().next();
            return Arrays.stream(key.split(":")).mapToInt(Integer::parseInt).toArray();
        }
    }

    public static LegacyMapper getInstance() { return INSTANCE.getValue(); }

    public ItemType getItemFromLegacy(int id) { return getItemFromLegacy(id, 0); }

    public ItemType getItemFromLegacy(int id, int data) { return items.forward.get(id + ":" + data); }

    public int[] getLegacyFromItem(ItemType item) { return items.reverse(item); }

    public BlockState getBlockFromLegacy(int id) { return getBlockFromLegacy(id, 0); }

    public BlockState getBlockFromLegacy(int id, int data) { return blocks.forward.get(id + ":" + data); }

    public int[] getLegacyFromBlock(BlockState state) { return blocks.reverse(state); }
}
