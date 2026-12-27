// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.cui;

/** One WorldEdit client selection update. The channel is owned by the mod. */
public interface CUIEvent {
    String getTypeId();
    String[] getParameters();
}
