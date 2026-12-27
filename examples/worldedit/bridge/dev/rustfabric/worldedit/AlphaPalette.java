// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later


package dev.rustfabric.worldedit;

import com.sk89q.worldedit.world.registry.LegacyMapper;

/** Resolve distinct MCEdit (id, metadata) pairs through the active legacy registry. */
public final class AlphaPalette {
    private AlphaPalette() {}

    public static String names(int[] pairs) {
        if ((pairs.length & 1) != 0 || pairs.length > 2048) {
            throw new IllegalArgumentException("Invalid legacy palette page");
        }
        var registry = LegacyMapper.getInstance();
        var names = new StringBuilder();
        for (int i = 0; i < pairs.length; i += 2) {
            var state = registry.getBlockFromLegacy(pairs[i], pairs[i + 1]);
            if (state != null) {
                String name = state.getAsString();
                if (name.length() > 65535 || name.indexOf('\n') >= 0 ||
                        names.length() + name.length() >= (8 << 20)) {
                    throw new IllegalArgumentException("Invalid legacy state name");
                }
                names.append(name);
            }
            names.append('\n');
        }
        return names.toString();
    }
}
