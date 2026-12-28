// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

import java.util.Objects;

public final class GuavaUtil {
    private GuavaUtil() {}

    public static <T> T firstNonNull(T preferred, T fallback) {
        return Objects.requireNonNullElse(preferred, fallback);
    }
}
