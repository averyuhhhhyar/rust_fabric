// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.entity;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.NbtValued;
import com.sk89q.worldedit.world.entity.EntityType;
import java.util.Objects;
import org.enginehub.linbus.tree.LinCompoundTag;

public class BaseEntity implements NbtValued {
    private final EntityType type;
    private LazyReference<LinCompoundTag> nbtData;

    public BaseEntity(EntityType type) { this.type = type; }

    // Constructors dispatch to the corresponding setter, including subclass overrides.
    @Deprecated
    @SuppressWarnings("this-escape")
    public BaseEntity(EntityType type, CompoundTag tag) {
        this(type);
        setNbtData(tag);
    }

    @SuppressWarnings("this-escape")
    public BaseEntity(EntityType type, LazyReference<LinCompoundTag> reference) {
        this(type);
        setNbtReference(reference);
    }

    @SuppressWarnings("this-escape")
    public BaseEntity(BaseEntity source) {
        this.type = Objects.requireNonNull(source).getType();
        setNbtReference(source.getNbtReference());
    }

    public EntityType getType() { return type; }

    @Override
    public LazyReference<LinCompoundTag> getNbtReference() { return nbtData; }

    @Override
    public void setNbtReference(LazyReference<LinCompoundTag> reference) { nbtData = reference; }
}
