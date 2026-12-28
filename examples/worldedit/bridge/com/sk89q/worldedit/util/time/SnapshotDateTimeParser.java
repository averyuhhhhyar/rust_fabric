// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.time;

import java.nio.file.Path;
import java.time.ZonedDateTime;

/** Return a timestamp for this snapshot, or null to try the next parser. */
public interface SnapshotDateTimeParser {
    ZonedDateTime detectDateTime(Path path);
}
