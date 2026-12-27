// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.operation;

import com.google.common.collect.Iterables;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.util.formatting.text.Component;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.List;

/** JVM continuations are owned by the caller's thread. A resume invokes at most one callback. */
public class OperationQueue implements Operation {
    private final List<Operation> operations;
    private final ArrayDeque<Operation> pending;
    private Operation current;

    public OperationQueue() { this(List.of()); }
    public OperationQueue(Operation... operations) { this(Arrays.asList(operations)); }
    public OperationQueue(Collection<Operation> operations) {
        pending = new ArrayDeque<>(operations);
        this.operations = new ArrayList<>(operations);
    }

    public void offer(Operation operation) {
        pending.addLast(operation);
        operations.add(operation);
    }

    @Override public Operation resume(RunContext run) throws WorldEditException {
        if (current == null) current = pending.pollFirst();
        if (current == null) return null;
        current = current.resume(run);
        if (current == null) current = pending.pollFirst();
        return current == null ? null : this;
    }

    @Override public void cancel() {
        // Upstream cancellation leaves the active continuation alone.
        for (var operation : pending) operation.cancel();
        pending.clear();
    }

    @Override public Iterable<Component> getStatusMessages() {
        return Iterables.concat(operations.stream().map(Operation::getStatusMessages).toList());
    }
}
