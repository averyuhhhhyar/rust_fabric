// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import java.io.DataInputStream;
import java.io.IOException;
import java.util.Map;

/** Compatibility view of the platform-provided block table used by the bundled registry. */
@Deprecated(forRemoval = true)
public final class BundledBlockData {
    private static final class Holder {
        static final BundledBlockData INSTANCE = new BundledBlockData();
    }

    private final Map<String, BlockEntry> entries = BundledRegistries.load(true, BlockEntry::new);

    private BundledBlockData() {}

    public static BundledBlockData getInstance() { return Holder.INSTANCE; }

    public BlockEntry findById(String id) {
        return entries.get(BundledRegistries.qualify(id));
    }

    public BlockMaterial getMaterialById(String id) {
        var entry = findById(id);
        return entry == null ? null : entry.material;
    }

    public static class BlockEntry {
        public String localizedName;
        private final BlockMaterial material;

        public BlockEntry() { material = new SimpleBlockMaterial(); }

        private BlockEntry(String label, DataInputStream input) throws IOException {
            localizedName = label;
            material = new SimpleBlockMaterial(input);
        }
    }
}
