// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io.file;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.util.formatting.text.Component;

public class FilenameException extends WorldEditException {
    private static final long serialVersionUID = 1L;

    private final String filename;

    public FilenameException(String filename) { this.filename = filename; }

    public FilenameException(String filename, Component message) {
        super(message);
        this.filename = filename;
    }

    @Deprecated
    public FilenameException(String filename, String message) {
        super(message);
        this.filename = filename;
    }

    public String getFilename() { return filename; }
}
