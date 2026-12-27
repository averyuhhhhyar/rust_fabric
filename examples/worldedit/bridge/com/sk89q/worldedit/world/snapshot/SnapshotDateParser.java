// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot;

import java.io.File;
import java.util.Calendar;

public interface SnapshotDateParser {
    Calendar detectDate(File file);
}
