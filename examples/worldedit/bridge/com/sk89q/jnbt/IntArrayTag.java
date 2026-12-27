// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinIntArrayTag;

@Deprecated
public final class IntArrayTag extends Tag<int[], LinIntArrayTag> {
    public IntArrayTag(int[] value) {
        this(LinIntArrayTag.of(value));
    }

    public IntArrayTag(LinIntArrayTag tag) {
        super(tag);
    }

    @Override
    public int[] getValue() {
        return linTag.value();
    }
}
