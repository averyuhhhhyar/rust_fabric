// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.cui;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector2;

public class SelectionCylinderEvent implements CUIEvent {
    protected final BlockVector3 pos;
    protected final Vector2 radius;

    public SelectionCylinderEvent(BlockVector3 pos, Vector2 radius) {
        this.pos = pos;
        this.radius = radius;
    }

    public String getTypeId() { return "cyl"; }

    public String[] getParameters() {
        return new String[] {Integer.toString(pos.x()), Integer.toString(pos.y()), Integer.toString(pos.z()),
            Double.toString(radius.x()), Double.toString(radius.z())};
    }
}
