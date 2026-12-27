// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import org.enginehub.linbus.tree.LinCompoundTag;

/** A non-null reference can resolve to null. Only getNbt() determines tag presence. */
public interface NbtValued {
    @Deprecated
    default boolean hasNbtData() { return getNbt() != null; }

    @Deprecated
    default CompoundTag getNbtData() {
        LinCompoundTag tag = getNbt();
        return tag == null ? null : new CompoundTag(tag);
    }

    @Deprecated
    default void setNbtData(CompoundTag tag) {
        setNbtReference(tag == null ? null : LazyReference.from(tag::toLinTag));
    }

    // Old implementations override only the JNBT methods. Check before delegating
    // in either direction so missing overrides cannot recurse into the defaults.
    @SuppressWarnings("deprecation")
    @NonAbstractForCompatibility(delegateName = "getNbtData", delegateParams = {})
    default LazyReference<LinCompoundTag> getNbtReference() {
        DeprecationUtil.checkDelegatingOverride(getClass());
        CompoundTag tag = getNbtData();
        return tag == null ? null : LazyReference.from(tag::toLinTag);
    }

    default LinCompoundTag getNbt() {
        LazyReference<LinCompoundTag> reference = getNbtReference();
        return reference == null ? null : reference.getValue();
    }

    @SuppressWarnings("deprecation")
    @NonAbstractForCompatibility(delegateName = "setNbtData", delegateParams = {CompoundTag.class})
    default void setNbtReference(LazyReference<LinCompoundTag> reference) {
        DeprecationUtil.checkDelegatingOverride(getClass());
        setNbtData(reference == null ? null : new CompoundTag(reference.getValue()));
    }

    default void setNbt(LinCompoundTag tag) {
        setNbtReference(tag == null ? null : LazyReference.computed(tag));
    }
}
