// SPDX-License-Identifier: GPL-3.0-or-later
package org.enginehub.linbus.tree;

import java.io.IOException;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.NoSuchElementException;
import java.util.Objects;
import net.minecraft.nbt.CompoundTag;
import org.enginehub.linbus.stream.LinStream;

public final class LinCompoundTag extends LinTag<Map<String, ? extends LinTag<?>>> {
    private final Map<String, LinTag<?>> fields;

    private LinCompoundTag(Map<String, ? extends LinTag<?>> values) {
        super(new CompoundTag());
        var copy = new LinkedHashMap<String, LinTag<?>>();
        values.forEach((key, value) -> {
            if (value instanceof LinEndTag) throw new IllegalArgumentException("End tag in compound");
            ((CompoundTag) handle).put(Objects.requireNonNull(key), stored(value));
            copy.put(key, value);
        });
        fields = Collections.unmodifiableMap(copy);
    }

    public static LinCompoundTag of(Map<String, ? extends LinTag<?>> values) {
        return new LinCompoundTag(values);
    }

    public static LinCompoundTag readFrom(LinStream input) throws IOException {
        return LinRootEntry.readFrom(input).value();
    }

    @Override
    public LinTagType<LinCompoundTag> type() {
        return LinTagType.compoundTag();
    }

    @Override
    public Map<String, LinTag<?>> value() {
        return fields;
    }

    @SuppressWarnings("unchecked")
    public <T extends LinTag<?>> T findTag(String key, LinTagType<T> type) {
        var child = fields.get(key);
        return child != null && child.type() == type ? (T) child : null;
    }

    @SuppressWarnings("unchecked")
    public <T extends LinTag<?>> T getTag(String key, LinTagType<T> type) {
        var child = fields.get(key);
        if (child == null) throw new NoSuchElementException("No tag under the name '" + key + "' exists");
        if (child.type() != type) {
            throw new IllegalStateException("Tag under '" + key + "' exists, but is a "
                + child.type().id() + " instead of " + type.id());
        }
        return (T) child;
    }

    public <T extends LinTag<?>> LinListTag<T> findListTag(String key, LinTagType<T> type) {
        return fields.get(key) instanceof LinListTag<?> list && list.elementType() == type
            ? list.asTypeChecked(type) : null;
    }

    public <T extends LinTag<?>> LinListTag<T> getListTag(String key, LinTagType<T> type) {
        var list = getTag(key, LinTagType.listTag());
        if (list.elementType() != type) {
            throw new IllegalStateException("Tag under '" + key + "' exists, but is a "
                + list.elementType().id() + " list instead of a " + type.id() + " list");
        }
        return list.asTypeChecked(type);
    }

    public static Builder builder() {
        return new Builder();
    }

    /** Required by callers constructing item and entity metadata. */
    public static final class Builder {
        private final Map<String, LinTag<?>> entries = new LinkedHashMap<>();

        private Builder() {}

        public Builder putString(String key, String text) {
            entries.put(Objects.requireNonNull(key), LinStringTag.of(text));
            return this;
        }

        public LinCompoundTag build() {
            return of(entries);
        }
    }
}
