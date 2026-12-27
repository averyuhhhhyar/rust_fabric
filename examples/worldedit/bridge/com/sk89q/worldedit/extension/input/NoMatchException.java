// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.input;

import com.sk89q.worldedit.util.formatting.text.Component;

public class NoMatchException extends InputParseException {
    private static final long serialVersionUID = 1L;

    public NoMatchException(Component message) { super(message); }
    public NoMatchException(Component message, Throwable cause) { super(message, cause); }

    @Deprecated
    public NoMatchException(String message) { super(message); }

    @Deprecated
    public NoMatchException(String message, Throwable cause) { super(message, cause); }
}
