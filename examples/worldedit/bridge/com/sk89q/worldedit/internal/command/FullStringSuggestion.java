// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.command;

/** A replacement range in the original command, measured in Java UTF-16 units. */
public record FullStringSuggestion(String escapedText, int replaceStart, int replaceEnd) {}
