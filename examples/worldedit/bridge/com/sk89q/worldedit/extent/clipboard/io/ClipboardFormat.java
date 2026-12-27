// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Set;

public interface ClipboardFormat {
    String getName();
    Set<String> getAliases();
    ClipboardReader getReader(InputStream stream) throws IOException;
    ClipboardWriter getWriter(OutputStream stream) throws IOException;
    String getPrimaryFileExtension();
    Set<String> getFileExtensions();

    @Deprecated
    default boolean isFormat(File file) { return isFormat(file.toPath()); }

    default boolean isFormat(Path path) {
        try (var input = Files.newInputStream(path)) {
            return isFormat(input);
        } catch (IOException unavailable) {
            return false;
        }
    }

    default boolean isFormat(InputStream input) { return false; }
}
