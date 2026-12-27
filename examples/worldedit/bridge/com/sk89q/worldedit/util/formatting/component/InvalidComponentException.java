// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.component;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.util.formatting.text.Component;

public class InvalidComponentException extends WorldEditException {
    private static final long serialVersionUID = 1L;

    @Deprecated
    public InvalidComponentException(String message) { super(message); }

    public InvalidComponentException(Component message) { super(message); }
}
