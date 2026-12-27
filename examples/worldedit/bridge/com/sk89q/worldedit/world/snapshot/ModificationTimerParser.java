// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot;

import java.io.File;
import java.util.Calendar;
import java.util.GregorianCalendar;

public class ModificationTimerParser implements SnapshotDateParser {
    @Override
    public Calendar detectDate(File file) {
        var result = new GregorianCalendar();
        result.setTimeInMillis(file.lastModified());
        return result;
    }
}
