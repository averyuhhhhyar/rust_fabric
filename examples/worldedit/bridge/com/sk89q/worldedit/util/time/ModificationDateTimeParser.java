// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.time;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.ZoneId;
import java.time.ZonedDateTime;

/** Use the original path provider to read the snapshot modification time. */
public class ModificationDateTimeParser implements SnapshotDateTimeParser {
    private static final ModificationDateTimeParser INSTANCE = new ModificationDateTimeParser();

    private ModificationDateTimeParser() {}

    public static ModificationDateTimeParser getInstance() { return INSTANCE; }

    @Override public ZonedDateTime detectDateTime(Path path) {
        if (!Files.exists(path)) return null;
        try {
            return Files.getLastModifiedTime(path).toInstant().atZone(ZoneId.systemDefault());
        } catch (IOException cause) {
            throw new UncheckedIOException(cause);
        }
    }
}
