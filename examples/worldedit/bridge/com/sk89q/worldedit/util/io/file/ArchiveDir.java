// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io.file;

import java.io.Closeable;
import java.nio.file.Path;

public interface ArchiveDir extends Closeable {
    Path getPath();
}
