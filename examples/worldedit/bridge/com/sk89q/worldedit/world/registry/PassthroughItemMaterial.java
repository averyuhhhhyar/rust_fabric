// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

@Deprecated(forRemoval = true)
@SuppressWarnings("removal")
public class PassthroughItemMaterial implements ItemMaterial {
    private static final ItemMaterial UNKNOWN = new SimpleItemMaterial(0, 0);
    private final ItemMaterial delegate;

    public PassthroughItemMaterial(ItemMaterial material) {
        delegate = material == null ? UNKNOWN : material;
    }

    @Override public int maxStackSize() { return delegate.maxStackSize(); }
    @Override public int maxDamage() { return delegate.maxDamage(); }
}
