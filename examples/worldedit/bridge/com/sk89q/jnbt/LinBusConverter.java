// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.io.DataOutputStream;
import org.enginehub.linbus.stream.LinStream;
import org.enginehub.linbus.tree.*;

/** Adapts the game-backed compatibility tags to the legacy JVM types. */
@Deprecated
public class LinBusConverter {
    private LinBusConverter() {}

    @SuppressWarnings("unchecked")
    public static <V, LT extends LinTag<? extends V>> Tag<V, LT> toJnbtTag(LT tag) {
        Tag<?, ?> view = switch (tag.type().id()) {
            case BYTE -> new ByteTag((LinByteTag) tag);
            case SHORT -> new ShortTag((LinShortTag) tag);
            case INT -> new IntTag((LinIntTag) tag);
            case LONG -> new LongTag((LinLongTag) tag);
            case FLOAT -> new FloatTag((LinFloatTag) tag);
            case DOUBLE -> new DoubleTag((LinDoubleTag) tag);
            case STRING -> new StringTag((LinStringTag) tag);
            case BYTE_ARRAY -> new ByteArrayTag((LinByteArrayTag) tag);
            case INT_ARRAY -> new IntArrayTag((LinIntArrayTag) tag);
            case LONG_ARRAY -> new LongArrayTag((LinLongArrayTag) tag);
            case COMPOUND -> new CompoundTag((LinCompoundTag) tag);
            case LIST -> new ListTag<>((LinListTag<LinTag<Object>>) tag);
            case END -> new EndTag();
        };
        return (Tag<V, LT>) view;
    }

    /** Hand off the existing stream at its current position, without copying or closing it. */
    public static LinStream convertStream(NBTInputStream input) {
        return () -> {
            var named = input.readNamedTag();
            return new LinRootEntry(named.getName(), (LinCompoundTag) named.getTag().toLinTag());
        };
    }

    public static DataOutputStream convertStream(NBTOutputStream output) {
        return output.os;
    }
}
