// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.command;

/** Original half-open offsets count UTF-16 units including quotes. */
public record ExtractedArg(String parsedText, int originalStart, int originalEnd, boolean unclosedQuote) {
    public ExtractedArg(String parsedText, int originalStart, int originalEnd) {
        this(parsedText, originalStart, originalEnd, false);
    }
}
