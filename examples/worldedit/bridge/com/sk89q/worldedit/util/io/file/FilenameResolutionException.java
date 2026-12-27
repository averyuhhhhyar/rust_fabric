// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io.file;

import com.sk89q.worldedit.util.formatting.text.Component;

public class FilenameResolutionException extends FilenameException {
    private static final long serialVersionUID = 1L;

    public FilenameResolutionException(String filename) { super(filename); }
    public FilenameResolutionException(String filename, Component message) { super(filename, message); }

    @Deprecated
    public FilenameResolutionException(String filename, String message) { super(filename, message); }
}
