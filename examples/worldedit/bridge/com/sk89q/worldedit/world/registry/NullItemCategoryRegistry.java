// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.sk89q.worldedit.world.item.ItemType;
import java.util.Collections;
import java.util.Set;

/** Fallback for platforms without item tags. */
public class NullItemCategoryRegistry implements ItemCategoryRegistry {
    @Override
    public Set<ItemType> getCategorisedByName(String category) {
        return Collections.emptySet();
    }
}
