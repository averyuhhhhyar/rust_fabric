// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot;

import java.io.File;
import java.util.Calendar;
import java.util.GregorianCalendar;
import java.util.regex.Pattern;

/** Legacy filenames use GregorianCalendar's lenient fields and zero-based month. */
public class YYMMDDHHIISSParser implements SnapshotDateParser {
    private static final Pattern DATE = Pattern.compile(
        "([0-9]+)[^0-9]?".repeat(5) + "([0-9]+)(?:\\..*)?");

    @Override
    public Calendar detectDate(File file) {
        var parts = DATE.matcher(file.getName());
        if (!parts.matches()) return null;
        int[] fields = new int[6];
        for (int i = 0; i < fields.length; i++) fields[i] = Integer.parseInt(parts.group(i + 1));
        var result = new GregorianCalendar();
        result.set(fields[0], fields[1], fields[2], fields[3], fields[4], fields[5]);
        return result;
    }
}
