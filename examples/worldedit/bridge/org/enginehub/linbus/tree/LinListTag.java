// SPDX-License-Identifier: GPL-3.0-or-later
package org.enginehub.linbus.tree;

import java.util.List;
import java.util.Objects;
import net.minecraft.nbt.ListTag;

public final class LinListTag<T extends LinTag<?>> extends LinTag<List<T>> {
    private final LinTagType<T> elementType;
    private final List<T> elements;

    private LinListTag(LinTagType<T> type, List<T> values) {
        super(new ListTag());
        elementType = Objects.requireNonNull(type);
        elements = List.copyOf(values);
        for (var value : elements) {
            if (value.type() != type || value instanceof LinEndTag) {
                throw new IllegalArgumentException("Inconsistent NBT list element type");
            }
            ((ListTag) handle).add(stored(value));
        }
    }

    public static <T extends LinTag<?>> LinListTag<T> of(LinTagType<T> type, List<T> values) {
        return new LinListTag<>(type, values);
    }

    public static <T extends LinTag<?>> LinListTag<T> empty(LinTagType<T> type) {
        return of(type, List.of());
    }

    @Override
    public LinTagType<LinListTag<T>> type() {
        return LinTagType.listTag();
    }

    public LinTagType<T> elementType() {
        return elementType;
    }

    @Override
    public List<T> value() {
        return elements;
    }

    @SuppressWarnings("unchecked")
    public <U extends LinTag<?>> LinListTag<U> asTypeChecked(LinTagType<U> type) {
        if (elementType != type) {
            throw new IllegalStateException("List is of type " + elementType.id() + ", not " + type.id());
        }
        // Construction validates each element and the list is immutable.
        return (LinListTag<U>) this;
    }

    public T get(int index) {
        return elements.get(index);
    }
}
