// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.pattern;

import com.sk89q.worldedit.extent.Extent;
import java.util.Objects;

public abstract class AbstractExtentPattern extends AbstractPattern implements ExtentPattern {
    private final Extent extent;

    public AbstractExtentPattern(Extent extent) {
        this.extent = Objects.requireNonNull(extent);
    }

    @Override public Extent getExtent() { return extent; }
}
