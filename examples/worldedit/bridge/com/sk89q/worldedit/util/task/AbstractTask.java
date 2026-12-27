// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.task;

import com.google.common.util.concurrent.AbstractFuture;
import java.util.Date;
import java.util.Objects;
import java.util.UUID;

/** Metadata belongs to the task, even when two tasks wrap the same future. */
public abstract class AbstractTask<V> extends AbstractFuture<V> implements Task<V> {
    private final String name;
    private final Object owner;
    private final UUID id = UUID.randomUUID();
    private final Date created = new Date();

    protected AbstractTask(String name, Object owner) {
        this.name = Objects.requireNonNull(name);
        this.owner = owner;
    }

    @Override public Date getCreationDate() { return created; }
    @Override public String getName() { return name; }
    @Override public Object getOwner() { return owner; }
    @Override public UUID getUniqueId() { return id; }
}
