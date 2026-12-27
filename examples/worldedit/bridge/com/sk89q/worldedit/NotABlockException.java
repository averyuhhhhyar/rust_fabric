// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.item.ItemType;

public class NotABlockException extends WorldEditException {
    private static final long serialVersionUID = 1L;
    public NotABlockException() {
        super(TranslatableComponent.of("worldedit.error.not-a-block"));
    }

    public NotABlockException(ItemType item) {
        super(TranslatableComponent.of("worldedit.error.not-a-block.item", item.getRichName()));
    }

    @Deprecated
    public NotABlockException(String item) {
        super(TranslatableComponent.of("worldedit.error.not-a-block.item", TextComponent.of(item)));
    }

    @Deprecated
    public NotABlockException(int item) {
        super(TranslatableComponent.of("worldedit.error.not-a-block.item", TextComponent.of(item)));
    }
}
