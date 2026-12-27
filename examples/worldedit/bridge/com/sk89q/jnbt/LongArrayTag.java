// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinLongArrayTag;

@Deprecated
public class LongArrayTag extends Tag<long[], LinLongArrayTag> {
    public LongArrayTag(long[] value) {
        this(LinLongArrayTag.of(value));
    }

    public LongArrayTag(LinLongArrayTag tag) {
        super(tag);
    }

    @Override
    public long[] getValue() {
        return linTag.value();
    }
}
