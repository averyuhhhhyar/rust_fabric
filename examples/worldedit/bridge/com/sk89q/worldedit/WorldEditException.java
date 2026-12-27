// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;

/** Checked failures from a detached selector. */
public abstract class WorldEditException extends Exception {
    private static final long serialVersionUID = 1L;

    protected WorldEditException() {}

    protected WorldEditException(String message) { super(message); }

    public Component getRichMessage() {
        return getMessage() == null ? null : TextComponent.of(getMessage());
    }
}
