// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io.file;

import com.sk89q.worldedit.util.formatting.text.Component;

public class InvalidFilenameException extends FilenameException {
    private static final long serialVersionUID = 1L;

    public InvalidFilenameException(String filename) { super(filename); }
    public InvalidFilenameException(String filename, Component message) { super(filename, message); }

    @Deprecated
    public InvalidFilenameException(String filename, String message) { super(filename, message); }
}
