// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.util.Map;
import java.util.Objects;
import org.enginehub.linbus.tree.LinCompoundTag;

@Deprecated
public class CompoundTagBuilder {
    private final LinCompoundTag.Builder builder;

    CompoundTagBuilder() {
        builder = LinCompoundTag.builder();
    }

    CompoundTagBuilder(LinCompoundTag source) {
        builder = source.toBuilder();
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
        builder.putByte(key, value);
        return this;
    }

    public CompoundTagBuilder putShort(String key, short value) {
        builder.putShort(key, value);
        return this;
    }

    public CompoundTagBuilder putInt(String key, int value) {
        builder.putInt(key, value);
        return this;
    }

    public CompoundTagBuilder putLong(String key, long value) {
        builder.putLong(key, value);
        return this;
    }

    public CompoundTagBuilder putFloat(String key, float value) {
        builder.putFloat(key, value);
        return this;
    }

    public CompoundTagBuilder putDouble(String key, double value) {
        builder.putDouble(key, value);
        return this;
    }

    public CompoundTagBuilder putString(String key, String value) {
        builder.putString(key, value);
        return this;
    }

    public CompoundTagBuilder putByteArray(String key, byte[] value) {
        builder.putByteArray(key, value);
        return this;
    }

    public CompoundTagBuilder putIntArray(String key, int[] value) {
        builder.putIntArray(key, value);
        return this;
    }

    public CompoundTagBuilder putLongArray(String key, long[] value) {
        builder.putLongArray(key, value);
        return this;
    }

    public CompoundTagBuilder remove(String key) {
        builder.remove(Objects.requireNonNull(key));
        return this;
    }

    public CompoundTag build() {
        return new CompoundTag(builder.build());
    }
}
