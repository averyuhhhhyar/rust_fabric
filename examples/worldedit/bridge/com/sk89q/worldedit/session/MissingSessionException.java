// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

public class MissingSessionException extends Exception {
    private static final long serialVersionUID = 1L;

    public MissingSessionException() {}
    public MissingSessionException(String message) { super(message); }
    public MissingSessionException(String message, Throwable cause) { super(message, cause); }
    public MissingSessionException(Throwable cause) { super(cause); }
}
