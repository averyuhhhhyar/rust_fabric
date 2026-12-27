// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io;

import com.sk89q.worldedit.WorldEdit;
import java.nio.file.Path;

/** Resolve a resource name against the current platform's working directory. */
public class WorldEditResourceLoader implements ResourceLoader {
    private final WorldEdit worldEdit;

    public WorldEditResourceLoader(WorldEdit worldEdit) { this.worldEdit = worldEdit; }

    @Override public Path getLocalResource(String pathName) {
        return worldEdit.getWorkingDirectoryPath(pathName);
    }
}
