// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io;

import com.sk89q.worldedit.util.formatting.text.Component;

public final class SchematicLoadException extends RuntimeException {
    private static final long serialVersionUID = 1L;
    @SuppressWarnings("serial") private final Component message;

    public SchematicLoadException(Component message) { this.message = message; }

    public Component getRichMessage() { return message; }
}
