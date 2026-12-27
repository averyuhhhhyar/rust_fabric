// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinTag;
import org.enginehub.linbus.tree.ToLinTag;

/** Legacy view of a LinBus tag. The original tag owns its value. */
@Deprecated
public abstract class Tag<V, LT extends LinTag<? extends V>> implements ToLinTag<LT> {
    protected final LT linTag;

    protected Tag(LT tag) {
        this.linTag = tag;
    }

    public V getValue() {
        return linTag.value();
    }

    @Override
    public LT toLinTag() {
        return linTag;
    }

    @Override
    public String toString() {
        return toLinTag().toString();
    }
}
