// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.cui;

import com.sk89q.worldedit.math.BlockVector3;

public class SelectionPointEvent implements CUIEvent {
    protected final int id;
    protected final BlockVector3 pos;
    protected final long area;

    @Deprecated
    public SelectionPointEvent(int id, BlockVector3 pos, int area) { this(id, pos, (long) area); }

    public SelectionPointEvent(int id, BlockVector3 pos, long area) {
        this.id = id;
        this.pos = pos;
        this.area = area;
    }

    public String getTypeId() { return "p"; }

    public String[] getParameters() {
        return new String[] {Integer.toString(id), Integer.toString(pos.x()), Integer.toString(pos.y()),
            Integer.toString(pos.z()), Long.toString(area)};
    }
}
