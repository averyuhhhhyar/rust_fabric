// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.util.List;
import org.enginehub.linbus.common.LinTagId;
import org.enginehub.linbus.tree.*;

@Deprecated
public final class ListTag<EV, E extends LinTag<EV>> extends Tag<Object, LinListTag<E>> {
    public ListTag(Class<? extends Tag<EV, E>> type, List<? extends Tag<EV, E>> values) {
        this(LinListTag.of(elementType(type), values.stream().map(Tag::toLinTag).toList()));
    }

    public ListTag(LinListTag<E> tag) {
        super(tag);
    }

    @Override
    public List<? extends Tag<EV, E>> getValue() {
        return linTag.value().stream().map(LinBusConverter::<EV, E>toJnbtTag).toList();
    }

    @SuppressWarnings("unchecked")
    static <V, L extends LinTag<V>> LinTagType<L> elementType(Class<? extends Tag<V, L>> type) {
        // The legacy class and LinBus's element type share the same NBT wire ID.
        int id = NBTUtils.getTypeCode(type);
        return (LinTagType<L>) LinTagType.fromId(LinTagId.fromId(id));
    }

    @SuppressWarnings("unchecked")
    public Class<? extends Tag<EV, E>> getType() {
        return (Class<? extends Tag<EV, E>>) NBTUtils.getTypeClass(linTag.elementType().id().id());
    }

    public ListTag<EV, E> setValue(List<? extends Tag<EV, E>> values) {
        return new ListTag<>(getType(), values);
    }

    private E element(int index) {
        // Stock distinguishes a negative index (throws) from an absent element.
        return index >= linTag.value().size() ? null : linTag.get(index);
    }

    public Tag<EV, E> getIfExists(int index) {
        E value = element(index);
        return value == null ? null : LinBusConverter.toJnbtTag(value);
    }

    public byte getByte(int index) {
        return element(index) instanceof LinByteTag value ? value.value() : 0;
    }

    public short getShort(int index) {
        return element(index) instanceof LinShortTag value ? value.value() : 0;
    }

    public int getInt(int index) {
        return element(index) instanceof LinIntTag value ? value.value() : 0;
    }

    public int asInt(int index) {
        return element(index) instanceof LinNumberTag<?> number ? number.value().intValue() : 0;
    }

    public long getLong(int index) {
        return element(index) instanceof LinLongTag value ? value.value() : 0;
    }

    public long asLong(int index) {
        return element(index) instanceof LinNumberTag<?> number ? number.value().longValue() : 0;
    }

    public float getFloat(int index) {
        return element(index) instanceof LinFloatTag value ? value.value() : 0;
    }

    public double getDouble(int index) {
        return element(index) instanceof LinDoubleTag value ? value.value() : 0;
    }

    public double asDouble(int index) {
        return element(index) instanceof LinNumberTag<?> number ? number.value().doubleValue() : 0;
    }

    public String getString(int index) {
        return element(index) instanceof LinStringTag value ? value.value() : "";
    }

    public byte[] getByteArray(int index) {
        return element(index) instanceof LinByteArrayTag value ? value.value() : new byte[0];
    }

    public int[] getIntArray(int index) {
        return element(index) instanceof LinIntArrayTag value ? value.value() : new int[0];
    }

    public List<? extends Tag<?, ?>> getList(int index) {
        return getListTag(index).getValue();
    }

    @SuppressWarnings("unchecked")
    public ListTag<?, ?> getListTag(int index) {
        if (element(index) instanceof LinListTag<?> nested) {
            // The legacy API casts the list's raw value to LinListTag before wrapping it.
            // Keep that checked cast for nested values, including its failure behavior.
            return new ListTag<>((LinListTag<LinTag<Object>>) (Object) nested.value());
        }
        return new ListTag<>(LinListTag.empty(LinTagType.endTag()));
    }

    public <T extends Tag<?, ?>> List<T> getList(int index, Class<T> type) {
        return getListTag(index).elements(type);
    }

    @SuppressWarnings("unchecked")
    <T extends Tag<?, ?>> List<T> elements(Class<T> type) {
        return getType().equals(type) ? (List<T>) getValue() : java.util.Collections.emptyList();
    }
}
