// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

@SuppressWarnings("serial")
public class NoCapablePlatformException extends RuntimeException {
    public NoCapablePlatformException() {}
    public NoCapablePlatformException(String message) { super(message); }
    public NoCapablePlatformException(String message, Throwable cause) { super(message, cause); }
    public NoCapablePlatformException(Throwable cause) { super(cause); }
}
