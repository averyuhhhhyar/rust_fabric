// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.internal.util.LogManagerCompat;
import dev.rustfabric.worldedit.StateLayout;
import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;

/** Platform defaults, with lazily loaded block and item metadata. */
@SuppressWarnings("removal")
public class BundledRegistries implements Registries {
    private static final BundledRegistries INSTANCE = new BundledRegistries();
    private final BlockRegistry blocks = new BundledBlockRegistry();
    private final ItemRegistry items = new BundledItemRegistry();
    private final EntityRegistry entities = new NullEntityRegistry();
    private final BiomeRegistry biomes = new NullBiomeRegistry();
    private final BlockCategoryRegistry blockTags = new NullBlockCategoryRegistry();
    private final ItemCategoryRegistry itemTags = new NullItemCategoryRegistry();

    protected BundledRegistries() {}

    public static BundledRegistries getInstance() { return INSTANCE; }

    @Override
    public BlockRegistry getBlockRegistry() { return blocks; }

    @Override
    public ItemRegistry getItemRegistry() { return items; }

    @Override
    public EntityRegistry getEntityRegistry() { return entities; }

    @Override
    public BiomeRegistry getBiomeRegistry() { return biomes; }

    @Override
    public BlockCategoryRegistry getBlockCategoryRegistry() { return blockTags; }

    @Override
    public ItemCategoryRegistry getItemCategoryRegistry() { return itemTags; }

    static String translationKey(String kind, String id) {
        String[] parts = id.split(":", 2);
        return kind + "." + parts[0] + "." + parts[1].replace('/', '.');
    }

    static URL loadRegistry(String name) throws IOException {
        var loader = WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.CONFIGURATION)
            .getResourceLoader();
        URL resource = loader.getResource(BundledRegistries.class, name + ".json");
        if (resource == null) throw new IOException("Could not find " + name + ".json");
        return resource;
    }

    private static String string(DataInputStream input) throws IOException {
        int length = input.readInt();
        if (length < 0 || length > input.available()) throw new IOException("Invalid registry string");
        return new String(input.readNBytes(length), StandardCharsets.UTF_8);
    }

    static String qualify(String id) {
        return id.contains(":") ? id : "minecraft:" + id;
    }

    @FunctionalInterface
    interface EntryReader<T> {
        T read(String label, DataInputStream input) throws IOException;
    }

    // The runtime resource may be replaced by the platform. Decode once per registry,
    // keeping all managed object allocation and all input lifetimes on this side.
    static <T> Map<String, T> load(boolean blocks, EntryReader<T> reader) {
        String name = blocks ? "blocks" : "items";
        int limit = 8 * 1024 * 1024;
        try (var source = loadRegistry(name).openStream()) {
            byte[] json = source.readNBytes(limit + 1);
            if (json.length > limit) throw new IOException("Registry exceeds input limit");
            byte[] buffer = new byte[Math.min(limit, Math.max(1024, json.length))];
            int used = StateLayout.bundled(json, buffer, blocks);
            if (used > buffer.length && used <= limit) {
                buffer = new byte[used];
                used = StateLayout.bundled(json, buffer, blocks);
            }
            if (used < 0 || used > buffer.length) throw new IOException("Invalid or oversized registry");
            var input = new DataInputStream(new ByteArrayInputStream(buffer, 0, used));
            Map<String, T> lookup = new HashMap<>();
            while (input.available() > 0) {
                String id = string(input);
                String label = string(input);
                lookup.put(id, reader.read(label, input));
            }
            return lookup;
        } catch (IOException | RuntimeException failure) {
            LogManagerCompat.getLogger().warn("Failed to load the built-in {} registry", name, failure);
            return Map.of();
        }
    }
}
