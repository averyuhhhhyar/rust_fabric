// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.worldedit.math.Vector2;

@SuppressWarnings("serial")
public class MissingChunkException extends ChunkStoreException {
    private final Vector2 position;

    public MissingChunkException() { this(null); }
    public MissingChunkException(Vector2 position) { this.position = position; }

    public Vector2 getChunkPosition() { return position; }
}
