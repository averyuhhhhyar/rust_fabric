// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;

public class WorldUnloadedException extends WorldEditException {
    private static final long serialVersionUID = 1L;

    public WorldUnloadedException() {
        super(TranslatableComponent.of("worldedit.error.world-unloaded"));
    }
}
