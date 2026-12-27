// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.input;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.util.formatting.text.Component;

public class InputParseException extends WorldEditException {
    private static final long serialVersionUID = 1L;

    public InputParseException(Component message) { super(message); }
    public InputParseException(Component message, Throwable cause) { super(message, cause); }

    @Deprecated
    public InputParseException(String message) { super(message); }

    @Deprecated
    public InputParseException(String message, Throwable cause) { super(message, cause); }
}
