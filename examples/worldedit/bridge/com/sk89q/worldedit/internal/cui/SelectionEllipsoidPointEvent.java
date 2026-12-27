// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.cui;

import com.sk89q.worldedit.math.BlockVector3;

public class SelectionEllipsoidPointEvent implements CUIEvent {
    protected final int id;
    protected final BlockVector3 pos;

    public SelectionEllipsoidPointEvent(int id, BlockVector3 pos) {
        this.id = id;
        this.pos = pos;
    }

    public String getTypeId() { return "e"; }

    public String[] getParameters() {
        return new String[] {Integer.toString(id), Integer.toString(pos.x()), Integer.toString(pos.y()),
            Integer.toString(pos.z())};
    }
}
