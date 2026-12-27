// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.internal.util.ClipboardTransformBaker;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.regions.Region;

public interface Clipboard extends Extent {
    Region getRegion();
    BlockVector3 getDimensions();
    BlockVector3 getOrigin();
    void setOrigin(BlockVector3 origin);
    default boolean hasBiomes() { return false; }
    default Clipboard transform(Transform transform) throws WorldEditException {
        return ClipboardTransformBaker.bakeTransform(this, transform);
    }
}
