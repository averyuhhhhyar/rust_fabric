// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.sk89q.worldedit.world.block.BlockType;
import java.util.Collections;
import java.util.Set;

/** Fallback for platforms without block tags. */
public class NullBlockCategoryRegistry implements BlockCategoryRegistry {
    @Override
    public Set<BlockType> getCategorisedByName(String category) {
        return Collections.emptySet();
    }
}
