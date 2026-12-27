// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinTag;

@Deprecated
public class CompoundTagBuilder {
    private final Map<String, LinTag<?>> builder = new LinkedHashMap<>();

    CompoundTagBuilder() {}

    CompoundTagBuilder(LinCompoundTag source) {
        builder.putAll(source.value());
    }

    public static CompoundTagBuilder create() {
        return new CompoundTagBuilder();
    }

    public CompoundTagBuilder put(String key, Tag<?, ?> value) {
        builder.put(Objects.requireNonNull(key), value.toLinTag());
        return this;
    }

    public CompoundTagBuilder putAll(Map<String, ? extends Tag<?, ?>> tags) {
        tags.forEach(this::put);
        return this;
    }

    public CompoundTagBuilder putByte(String key, byte value) {
        return put(key, new ByteTag(value));
    }

    public CompoundTagBuilder putShort(String key, short value) {
        return put(key, new ShortTag(value));
    }

    public CompoundTagBuilder putInt(String key, int value) {
        return put(key, new IntTag(value));
    }

    public CompoundTagBuilder putLong(String key, long value) {
        return put(key, new LongTag(value));
    }

    public CompoundTagBuilder putFloat(String key, float value) {
        return put(key, new FloatTag(value));
    }

    public CompoundTagBuilder putDouble(String key, double value) {
        return put(key, new DoubleTag(value));
    }

    public CompoundTagBuilder putString(String key, String value) {
        return put(key, new StringTag(value));
    }

    public CompoundTagBuilder putByteArray(String key, byte[] value) {
        return put(key, new ByteArrayTag(value));
    }

    public CompoundTagBuilder putIntArray(String key, int[] value) {
        return put(key, new IntArrayTag(value));
    }

    public CompoundTagBuilder putLongArray(String key, long[] value) {
        return put(key, new LongArrayTag(value));
    }

    public CompoundTagBuilder remove(String key) {
        builder.remove(Objects.requireNonNull(key));
        return this;
    }

    public CompoundTag build() {
        return new CompoundTag(LinCompoundTag.of(builder));
    }
}
