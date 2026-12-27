// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import org.enginehub.linbus.tree.LinByteArrayTag;

@Deprecated
public final class ByteArrayTag extends Tag<byte[], LinByteArrayTag> {
    public ByteArrayTag(byte[] value) {
        this(LinByteArrayTag.of(value));
    }

    public ByteArrayTag(LinByteArrayTag tag) {
        super(tag);
    }

    @Override
    public byte[] getValue() {
        return linTag.value();
    }
}
