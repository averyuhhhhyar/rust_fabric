// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.sk89q.worldedit.entity.BaseEntity;

/** Platforms without entity metadata cannot resolve entity ids. */
public class NullEntityRegistry implements EntityRegistry {
    @Override
    public BaseEntity createFromId(String id) { return null; }
}
