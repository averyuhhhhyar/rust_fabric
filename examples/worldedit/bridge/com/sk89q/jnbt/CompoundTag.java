// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinTag;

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
}
