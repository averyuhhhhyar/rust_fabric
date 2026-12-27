// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.util.Collection;
import org.enginehub.linbus.tree.LinListTag;
import org.enginehub.linbus.tree.LinTag;

@Deprecated
public class ListTagBuilder<V, LT extends LinTag<V>> {
    private final LinListTag.Builder<LT> builder;

    ListTagBuilder(Class<? extends Tag<V, LT>> type) {
        builder = LinListTag.builder(ListTag.elementType(type));
    }

    public static <V, LT extends LinTag<V>> ListTagBuilder<V, LT> create(Class<? extends Tag<V, LT>> type) {
        return new ListTagBuilder<>(type);
    }

    @SafeVarargs
    @SuppressWarnings("unchecked")
    public static <V, LT extends LinTag<V>> ListTagBuilder<V, LT> createWith(Tag<V, LT>... entries) {
        if (entries.length == 0) {
            throw new IllegalArgumentException("This method needs an array of at least one entry");
        }
        var type = (Class<? extends Tag<V, LT>>) entries[0].getClass();
        var result = create(type);
        for (var entry : entries) {
            if (!type.isInstance(entry)) {
                throw new IllegalArgumentException("An array of different tag types was provided");
            }
            result.add(entry);
        }
        return result;
    }

    public ListTagBuilder<V, LT> add(Tag<V, LT> value) {
        builder.add(value.toLinTag());
        return this;
    }

    public ListTagBuilder<V, LT> addAll(Collection<? extends Tag<V, LT>> values) {
        values.forEach(this::add);
        return this;
    }

    public ListTag<V, LT> build() {
        return new ListTag<>(builder.build());
    }
}
