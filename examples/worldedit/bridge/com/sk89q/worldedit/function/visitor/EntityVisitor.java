// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.function.visitor;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.function.EntityFunction;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;

/** Keep caller-owned iterators and callbacks on their originating JVM thread. */
public class EntityVisitor implements Operation {
    private final Iterator<? extends Entity> iterator;
    private final EntityFunction function;
    private int affected;

    public EntityVisitor(Iterator<? extends Entity> iterator, EntityFunction function) {
        this.iterator = Objects.requireNonNull(iterator);
        this.function = Objects.requireNonNull(function);
    }

    public int getAffected() { return affected; }

    @Override public Operation resume(RunContext run) throws WorldEditException {
        while (iterator.hasNext()) {
            if (function.apply(iterator.next())) affected++;
        }
        return null;
    }

    @Override public void cancel() {}

    @Override public Iterable<Component> getStatusMessages() {
        return List.of(TranslatableComponent.of("worldedit.operation.affected.entity",
            TextComponent.of(getAffected())).color(TextColor.LIGHT_PURPLE));
    }
}
