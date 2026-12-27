// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinFloatTag;

@Deprecated
public final class FloatTag extends Tag<Float, LinFloatTag> {
    public FloatTag(float value) {
        this(LinFloatTag.of(value));
    }

    public FloatTag(LinFloatTag tag) {
        super(tag);
    }

    @Override
    public Float getValue() {
        return linTag.value();
    }
}
