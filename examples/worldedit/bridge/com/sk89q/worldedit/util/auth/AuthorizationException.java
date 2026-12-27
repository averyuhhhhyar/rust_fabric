// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.auth;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;

public class AuthorizationException extends WorldEditException {
    private static final long serialVersionUID = 1L;
    public AuthorizationException() { this(TranslatableComponent.of("worldedit.command.permissions")); }
    public AuthorizationException(Component message) { super(message); }
    public AuthorizationException(Component message, Throwable cause) { super(message, cause); }
    public AuthorizationException(Throwable cause) { super(cause); }
    @Deprecated public AuthorizationException(String message) { super(message); }
    @Deprecated public AuthorizationException(String message, Throwable cause) { super(message, cause); }
}
