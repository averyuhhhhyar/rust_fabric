// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

public class TransientSessionException extends Exception {
    private static final long serialVersionUID = 1L;

    public TransientSessionException() {}
    public TransientSessionException(String message) { super(message); }
    public TransientSessionException(String message, Throwable cause) { super(message, cause); }
    public TransientSessionException(Throwable cause) { super(cause); }
}
