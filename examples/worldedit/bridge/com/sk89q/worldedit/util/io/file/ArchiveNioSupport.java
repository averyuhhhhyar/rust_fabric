// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io.file;

import java.io.IOException;
import java.nio.file.Path;
import java.util.Optional;

public interface ArchiveNioSupport {
    Optional<ArchiveDir> tryOpenAsDir(Path archive) throws IOException;
}
