// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.List;

@Deprecated
public final class NBTConstants {
    private NBTConstants() {}

    public static final Charset CHARSET = StandardCharsets.UTF_8;
    public static final int TYPE_END = 0;
    public static final int TYPE_BYTE = 1;
    public static final int TYPE_SHORT = 2;
    public static final int TYPE_INT = 3;
    public static final int TYPE_LONG = 4;
    public static final int TYPE_FLOAT = 5;
    public static final int TYPE_DOUBLE = 6;
    public static final int TYPE_BYTE_ARRAY = 7;
    public static final int TYPE_STRING = 8;
    public static final int TYPE_LIST = 9;
    public static final int TYPE_COMPOUND = 10;
    public static final int TYPE_INT_ARRAY = 11;
    public static final int TYPE_LONG_ARRAY = 12;

    // ListTag.class has no type parameters at runtime. All entries are Tag subclasses.
    static final List<Class<?>> TYPES = List.of(
        EndTag.class, ByteTag.class, ShortTag.class, IntTag.class, LongTag.class,
        FloatTag.class, DoubleTag.class, ByteArrayTag.class, StringTag.class,
        ListTag.class, CompoundTag.class, IntArrayTag.class, LongArrayTag.class
    );

    @SuppressWarnings("unchecked")
    public static Class<? extends Tag<?, ?>> getClassFromType(int id) {
        if (id < 0 || id >= TYPES.size()) {
            throw new IllegalArgumentException("Unknown tag type ID of " + id);
        }
        return (Class<? extends Tag<?, ?>>) TYPES.get(id);
    }
}
