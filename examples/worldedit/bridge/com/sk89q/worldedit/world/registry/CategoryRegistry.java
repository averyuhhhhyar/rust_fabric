// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.sk89q.worldedit.registry.Category;
import com.sk89q.worldedit.registry.Keyed;
import java.util.Set;

public interface CategoryRegistry<T extends Keyed> {
    Set<T> getCategorisedByName(String category);

    default Set<T> getAll(Category<T> category) {
        return getCategorisedByName(category.id());
    }
}
