// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinByteTag;

@Deprecated
public final class ByteTag extends Tag<Byte, LinByteTag> {
    public ByteTag(byte value) {
        this(LinByteTag.of(value));
    }

    public ByteTag(LinByteTag tag) {
        super(tag);
    }

    @Override
    public Byte getValue() {
        return linTag.value();
    }
}
