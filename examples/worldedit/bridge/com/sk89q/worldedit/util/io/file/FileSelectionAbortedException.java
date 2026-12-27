// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io.file;

import com.sk89q.worldedit.util.formatting.text.Component;

public class FileSelectionAbortedException extends FilenameException {
    private static final long serialVersionUID = 1L;

    public FileSelectionAbortedException() { super(""); }
    public FileSelectionAbortedException(Component message) { super("", message); }

    @Deprecated
    public FileSelectionAbortedException(String message) { super("", message); }
}
