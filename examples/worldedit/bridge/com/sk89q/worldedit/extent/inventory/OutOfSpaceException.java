// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.inventory;

import com.sk89q.worldedit.world.block.BlockType;

@SuppressWarnings("serial")
public class OutOfSpaceException extends BlockBagException {
    private final BlockType type;

    public OutOfSpaceException(BlockType type) { this.type = type; }
    public BlockType getType() { return type; }
}
