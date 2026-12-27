// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import java.io.DataInputStream;
import java.io.IOException;
import java.util.Map;

/** Compatibility view of the platform-provided item table used by the bundled registry. */
@Deprecated(forRemoval = true)
@SuppressWarnings("removal")
public final class BundledItemData {
    private static final class Holder {
        static final BundledItemData INSTANCE = new BundledItemData();
    }

    private final Map<String, ItemEntry> entries = BundledRegistries.load(false, ItemEntry::new);

    private BundledItemData() {}

    @Deprecated
    public static BundledItemData getInstance() { return Holder.INSTANCE; }

    @Deprecated
    public ItemEntry findById(String id) {
        return entries.get(BundledRegistries.qualify(id));
    }

    @Deprecated(forRemoval = true)
    public ItemMaterial getMaterialById(String id) {
        var entry = findById(id);
        return entry == null ? null : new SimpleItemMaterial(entry.maxStackSize, entry.maxDamage);
    }

    public static class ItemEntry {
        public String localizedName;
        private int maxStackSize;
        private int maxDamage;

        public ItemEntry() {}

        private ItemEntry(String label, DataInputStream input) throws IOException {
            localizedName = label;
            maxStackSize = input.readInt();
            maxDamage = input.readInt();
        }
    }
}
