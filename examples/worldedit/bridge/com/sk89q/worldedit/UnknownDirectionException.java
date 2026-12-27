// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;

public class UnknownDirectionException extends WorldEditException {
    private static final long serialVersionUID = 1L;
    private final String direction;

    public UnknownDirectionException(String direction) {
        super(TranslatableComponent.of("worldedit.error.unknown-direction", TextComponent.of(direction)));
        this.direction = direction;
    }

    public String getDirection() { return direction; }
}
