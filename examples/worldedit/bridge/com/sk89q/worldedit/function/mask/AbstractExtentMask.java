// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.extent.Extent;
import java.util.Objects;

public abstract class AbstractExtentMask extends AbstractMask {
    private Extent extent;

    protected AbstractExtentMask(Extent extent) { this.extent = extent; }
    public Extent getExtent() { return extent; }
    public void setExtent(Extent value) { extent = Objects.requireNonNull(value); }
}
