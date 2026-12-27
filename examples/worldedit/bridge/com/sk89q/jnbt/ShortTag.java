// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinShortTag;

@Deprecated
public final class ShortTag extends Tag<Short, LinShortTag> {
    public ShortTag(short value) {
        this(LinShortTag.of(value));
    }

    public ShortTag(LinShortTag tag) {
        super(tag);
    }

    @Override
    public Short getValue() {
        return linTag.value();
    }
}
