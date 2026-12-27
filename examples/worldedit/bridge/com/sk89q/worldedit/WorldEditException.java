// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.util.formatting.WorldEditText;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import java.util.Locale;

/** Preserve the component for the receiver and capture the exception text at creation. */
public abstract class WorldEditException extends Exception {
    private static final long serialVersionUID = 1L;
    @SuppressWarnings("serial")
    private final Component rich;

    protected WorldEditException() { rich = null; }

    protected WorldEditException(Component message) {
        super(WorldEditText.reduceToText(message, Locale.getDefault()));
        rich = message;
    }

    protected WorldEditException(Component message, Throwable cause) {
        super(WorldEditText.reduceToText(message, Locale.getDefault()), cause);
        rich = message;
    }

    protected WorldEditException(Throwable cause) {
        super(cause);
        rich = null;
    }

    @Deprecated
    protected WorldEditException(String message) {
        super(message);
        rich = TextComponent.of(message);
    }

    @Deprecated
    protected WorldEditException(String message, Throwable cause) {
        super(message, cause);
        rich = TextComponent.of(message);
    }

    public Component getRichMessage() { return rich; }
}
