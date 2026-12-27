// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.history;

import com.sk89q.worldedit.extent.Extent;

public class UndoContext {
    private Extent extent;

    public Extent getExtent() { return extent; }
    public void setExtent(Extent extent) { this.extent = extent; }
}
