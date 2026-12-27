// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinListTag;
import org.enginehub.linbus.tree.LinNumberTag;
import org.enginehub.linbus.tree.LinTag;
import org.enginehub.linbus.tree.LinTagType;

@Deprecated
public final class CompoundTag extends Tag<Object, LinCompoundTag> {
    public CompoundTag(LinCompoundTag tag) {
        super(tag);
    }

    public CompoundTag(Map<String, Tag<?, ?>> value) {
        this(unwrap(value));
    }

    private static LinCompoundTag unwrap(Map<String, Tag<?, ?>> values) {
        var tags = new LinkedHashMap<String, LinTag<?>>();
        values.forEach((name, value) -> tags.put(name, value.toLinTag()));
        return LinCompoundTag.of(tags);
    }

    public boolean containsKey(String key) {
        return linTag.value().containsKey(key);
    }

    @Override
    public Map<String, Tag<?, ?>> getValue() {
        var tags = new LinkedHashMap<String, Tag<?, ?>>();
        linTag.value().forEach((name, tag) -> tags.put(name, LinBusConverter.toJnbtTag(tag)));
        return Collections.unmodifiableMap(tags);
    }

    public CompoundTag setValue(Map<String, Tag<?, ?>> value) {
        return new CompoundTag(value);
    }

    public CompoundTagBuilder createBuilder() {
        return new CompoundTagBuilder(linTag);
    }

    public byte getByte(String key) {
        var value = linTag.findTag(key, LinTagType.byteTag());
        return value == null ? 0 : value.value();
    }

    public short getShort(String key) {
        var value = linTag.findTag(key, LinTagType.shortTag());
        return value == null ? 0 : value.value();
    }

    public int getInt(String key) {
        var value = linTag.findTag(key, LinTagType.intTag());
        return value == null ? 0 : value.value();
    }

    public int asInt(String key) {
        return linTag.value().get(key) instanceof LinNumberTag<?> number ? number.value().intValue() : 0;
    }

    public long getLong(String key) {
        var value = linTag.findTag(key, LinTagType.longTag());
        return value == null ? 0 : value.value();
    }

    public long asLong(String key) {
        return linTag.value().get(key) instanceof LinNumberTag<?> number ? number.value().longValue() : 0;
    }

    public float getFloat(String key) {
        var value = linTag.findTag(key, LinTagType.floatTag());
        return value == null ? 0 : value.value();
    }

    public double getDouble(String key) {
        var value = linTag.findTag(key, LinTagType.doubleTag());
        return value == null ? 0 : value.value();
    }

    public double asDouble(String key) {
        return linTag.value().get(key) instanceof LinNumberTag<?> number ? number.value().doubleValue() : 0;
    }

    public String getString(String key) {
        var value = linTag.findTag(key, LinTagType.stringTag());
        return value == null ? "" : value.value();
    }

    public byte[] getByteArray(String key) {
        var value = linTag.findTag(key, LinTagType.byteArrayTag());
        return value == null ? new byte[0] : value.value();
    }

    public int[] getIntArray(String key) {
        var value = linTag.findTag(key, LinTagType.intArrayTag());
        return value == null ? new int[0] : value.value();
    }

    public long[] getLongArray(String key) {
        var value = linTag.findTag(key, LinTagType.longArrayTag());
        return value == null ? new long[0] : value.value();
    }

    public List<? extends Tag<?, ?>> getList(String key) {
        return getListTag(key).getValue();
    }

    @SuppressWarnings("unchecked")
    public <EV, E extends LinTag<EV>> ListTag<EV, E> getListTag(String key) {
        LinListTag<E> value = linTag.findTag(key, LinTagType.listTag());
        // Legacy callers expect a typed empty list with the end marker for a missing key.
        return new ListTag<>(value != null ? value : LinListTag.empty((LinTagType<E>) LinTagType.endTag()));
    }

    public <T extends Tag<?, ?>> List<T> getList(String key, Class<T> type) {
        return getListTag(key).elements(type);
    }
}
