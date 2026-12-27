// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

public enum Preference {
    PREFERRED, NORMAL, PREFER_OTHERS;

    public boolean isPreferredOver(Preference other) { return compareTo(other) < 0; }
}
