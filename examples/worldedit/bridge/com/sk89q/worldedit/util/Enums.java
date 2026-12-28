// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

import java.util.Objects;

public final class Enums {
    private Enums() {}

    /** Try aliases in the supplied order, preserving exact enum spelling. */
    public static <T extends Enum<T>> T findByValue(Class<T> type, String... aliases) {
        Objects.requireNonNull(type);
        for (String alias : aliases) {
            try {
                return Enum.valueOf(type, alias);
            } catch (IllegalArgumentException ignored) {
                // A renamed enum constant may be present under another alias.
            }
        }
        return null;
    }
}
