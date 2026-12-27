// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

@SuppressWarnings("serial")
public class MissingWorldException extends ChunkStoreException {
    private final String worldName;

    public MissingWorldException() {
        this(null);
    }

    public MissingWorldException(String worldName) {
        this(null, worldName);
    }

    public MissingWorldException(String message, String worldName) {
        super(message);
        this.worldName = worldName;
    }

    public String getWorldName() {
        return worldName;
    }
}
