// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinIntTag;

@Deprecated
public final class IntTag extends Tag<Integer, LinIntTag> {
    public IntTag(int value) {
        this(LinIntTag.of(value));
    }

    public IntTag(LinIntTag tag) {
        super(tag);
    }

    @Override
    public Integer getValue() {
        return linTag.value();
    }
}
