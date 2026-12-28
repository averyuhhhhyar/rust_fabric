// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.time;

import dev.rustfabric.worldedit.SnapshotFiles;
import dev.rustfabric.worldedit.SnapshotStorage;
import java.nio.file.Path;
import java.time.ZoneId;
import java.time.ZonedDateTime;

/** Rust matches the innermost dated path element. The JVM owns the local time zone. */
public class FileNameDateTimeParser implements SnapshotDateTimeParser {
    private static final FileNameDateTimeParser INSTANCE = new FileNameDateTimeParser();

    private FileNameDateTimeParser() {}

    public static FileNameDateTimeParser getInstance() { return INSTANCE; }

    @Override public ZonedDateTime detectDateTime(Path path) {
        int[] time = new int[6];
        if (!SnapshotStorage.civil(SnapshotFiles.encode(path.toString()), time)) return null;
        return ZonedDateTime.of(time[0], time[1], time[2], time[3], time[4], time[5], 0, ZoneId.systemDefault());
    }
}
