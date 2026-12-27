// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinDoubleTag;

@Deprecated
public final class DoubleTag extends Tag<Double, LinDoubleTag> {
    public DoubleTag(double value) {
        this(LinDoubleTag.of(value));
    }

    public DoubleTag(LinDoubleTag tag) {
        super(tag);
    }

    @Override
    public Double getValue() {
        return linTag.value();
    }
}
