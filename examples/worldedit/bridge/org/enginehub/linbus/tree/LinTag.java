// SPDX-License-Identifier: GPL-3.0-or-later
package org.enginehub.linbus.tree;

import dev.rustfabric.worldedit.NativeNbt;
import net.minecraft.nbt.Tag;

/** The legacy JVM descriptor identifies a read-only view of a game tag. */
public abstract class LinTag<T> extends NativeNbt.View implements ToLinTag<LinTag<T>> {
    LinTag(Tag tag) {
        super(tag);
    }

    static Tag stored(LinTag<?> view) {
        return view.handle;
    }

    public abstract LinTagType<? extends LinTag<T>> type();
    public abstract T value();

    @Override
    public final LinTag<T> toLinTag() {
        return this;
    }

    @Override
    public final boolean equals(Object other) {
        return other instanceof LinTag<?> view && handle.equals(view.handle);
    }

    @Override
    public final int hashCode() {
        return handle.hashCode();
    }

    @Override
    public final String toString() {
        return handle.toString();
    }
}
