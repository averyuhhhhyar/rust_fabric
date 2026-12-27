// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.WorldEdit;

/** Consult the mutable platform configuration on the thread handling this click. */
public final class CyclePolicy {
    private CyclePolicy() {}

    public static boolean requiresOverride(String blockId) {
        var allowed = WorldEdit.getInstance().getConfiguration().allowedDataCycleBlocks;
        return !allowed.isEmpty() && !allowed.contains(blockId);
    }
}
