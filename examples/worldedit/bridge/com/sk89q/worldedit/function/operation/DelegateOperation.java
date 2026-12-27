// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.operation;

import com.google.common.collect.Iterables;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.util.formatting.text.Component;
import java.util.Objects;

public class DelegateOperation implements Operation {
    private final Operation owner;
    private Operation active;

    public DelegateOperation(Operation original, Operation delegate) {
        owner = Objects.requireNonNull(original);
        active = Objects.requireNonNull(delegate);
    }

    @Override
    public Operation resume(RunContext run) throws WorldEditException {
        active = active.resume(run);
        return active == null ? owner : this;
    }

    @Override public void cancel() {
        active.cancel();
        owner.cancel();
    }

    @Override public Iterable<Component> getStatusMessages() {
        return Iterables.concat(owner.getStatusMessages(), active.getStatusMessages());
    }
}
