// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

public class MaxChangedBlocksException extends WorldEditException {
    private static final long serialVersionUID = 1L;
    int maxBlocks;

    public MaxChangedBlocksException(int maxBlocks) { this.maxBlocks = maxBlocks; }

    public int getBlockLimit() { return maxBlocks; }
}
