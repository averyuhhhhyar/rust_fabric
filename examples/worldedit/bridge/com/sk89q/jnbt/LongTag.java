// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinLongTag;

@Deprecated
public final class LongTag extends Tag<Long, LinLongTag> {
    public LongTag(long value) {
        this(LinLongTag.of(value));
    }

    public LongTag(LinLongTag tag) {
        super(tag);
    }

    @Override
    public Long getValue() {
        return linTag.value();
    }
}
