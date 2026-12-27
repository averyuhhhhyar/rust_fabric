// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.schematic.backends;

import java.nio.file.Path;
import java.util.Set;

public interface SchematicsBackend {
    void init();
    void uninit();
    Set<Path> getPaths();
    void update();
}
