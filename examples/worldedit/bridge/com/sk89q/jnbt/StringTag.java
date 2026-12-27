// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinStringTag;

@Deprecated
public final class StringTag extends Tag<String, LinStringTag> {
    public StringTag(String value) {
        this(LinStringTag.of(java.util.Objects.requireNonNull(value)));
    }

    public StringTag(LinStringTag tag) {
        super(tag);
    }

    @Override
    public String getValue() {
        return linTag.value();
    }
}
