// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.util.formatting.text.Component;

/** Actor operations used by placement and selection limits. */
public interface Actor {
    String getName();
    boolean isPlayer();
    boolean hasPermission(String permission);
    void print(Component message);
}
