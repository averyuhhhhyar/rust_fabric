// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.world.item.ItemType;

public class InvalidToolBindException extends WorldEditException {
    private static final long serialVersionUID = 1L;
    @SuppressWarnings("serial")
    private final ItemType item;

    public InvalidToolBindException(ItemType item, Component message) {
        super(message);
        this.item = item;
    }

    @Deprecated
    public InvalidToolBindException(ItemType item, String message) {
        super(message);
        this.item = item;
    }

    public ItemType getItemType() { return item; }
}
