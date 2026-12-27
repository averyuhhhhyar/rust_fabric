// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

/** A caller may request a platform-specific extension. A missing facet returns null. */
public interface Faceted {
    <T> T getFacet(Class<? extends T> type);
}
