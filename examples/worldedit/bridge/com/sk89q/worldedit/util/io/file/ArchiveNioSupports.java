// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io.file;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.ServiceLoader;

public class ArchiveNioSupports {
    private static final List<ArchiveNioSupport> PROVIDERS = providers();
    // Only a built-in ZIP provider can be delegated to the native filesystem reader.
    private static final ArchiveNioSupport COMBINED = PROVIDERS.size() == 1
        ? ZipArchiveNioSupport.getInstance() : ArchiveNioSupports::tryOpenAsDir;

    private ArchiveNioSupports() {}

    private static List<ArchiveNioSupport> providers() {
        var result = new ArrayList<ArchiveNioSupport>();
        result.add(ZipArchiveNioSupport.getInstance());
        ServiceLoader.load(ArchiveNioSupport.class).forEach(result::add);
        return List.copyOf(result);
    }

    public static Optional<ArchiveDir> tryOpenAsDir(Path archive) throws IOException {
        for (ArchiveNioSupport provider : PROVIDERS) {
            var opened = provider.tryOpenAsDir(archive);
            if (opened.isPresent()) return opened;
        }
        return Optional.empty();
    }

    public static ArchiveNioSupport combined() { return COMBINED; }

    public static Path skipRootSameName(Path root, String name) throws IOException {
        Path nested = root.resolve(name);
        if (!Files.isDirectory(nested)) return root;
        try (var entries = Files.list(root)) {
            return entries.allMatch(Files::isDirectory) ? nested : root;
        }
    }
}
