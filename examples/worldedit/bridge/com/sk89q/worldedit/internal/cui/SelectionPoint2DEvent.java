// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.cui;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;

public class SelectionPoint2DEvent implements CUIEvent {
    protected final int id;
    protected final int blockX;
    protected final int blockZ;
    protected final long area;

    @Deprecated
    public SelectionPoint2DEvent(int id, BlockVector2 pos, int area) { this(id, pos, (long) area); }
    @Deprecated
    public SelectionPoint2DEvent(int id, BlockVector3 pos, int area) { this(id, pos, (long) area); }

    public SelectionPoint2DEvent(int id, BlockVector3 pos, long area) {
        this(id, pos.toBlockVector2(), area);
    }

    public SelectionPoint2DEvent(int id, BlockVector2 pos, long area) {
        this.id = id;
        this.area = area;
        blockX = pos.x();
        blockZ = pos.z();
    }

    public String getTypeId() { return "p2"; }

    public String[] getParameters() {
        return new String[] {Integer.toString(id), Integer.toString(blockX), Integer.toString(blockZ), Long.toString(area)};
    }
}
