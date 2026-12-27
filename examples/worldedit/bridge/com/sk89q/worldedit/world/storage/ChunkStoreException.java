// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.worldedit.world.DataException;

@SuppressWarnings("serial")
public class ChunkStoreException extends DataException {
    public ChunkStoreException() {}
    public ChunkStoreException(String message) { super(message); }
}
