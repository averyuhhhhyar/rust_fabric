// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.task;

import com.google.common.util.concurrent.MoreExecutors;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** Hold a task only until the registered future signals completion. */
public class SimpleSupervisor implements Supervisor {
    // A monitor call has its own identity, even for equal tasks. Removal
    // cannot call user-defined equals/hashCode while the list is locked.
    private static final class Entry {
        final Task<?> task;
        Entry(Task<?> task) { this.task = Objects.requireNonNull(task); }
    }

    private final List<Entry> entries = new ArrayList<>();

    @Override
    public List<Task<?>> getTasks() {
        synchronized (entries) {
            var snapshot = new ArrayList<Task<?>>(entries.size());
            for (var entry : entries) snapshot.add(entry.task);
            return snapshot;
        }
    }

    @Override
    public void monitor(Task<?> task) {
        var entry = new Entry(task);
        synchronized (entries) {
            entries.add(entry);
        }
        // addListener may complete inline or call back from another thread.
        try {
            task.addListener(() -> remove(entry), MoreExecutors.directExecutor());
        } catch (RuntimeException | Error failure) {
            remove(entry);
            throw failure;
        }
    }

    private void remove(Entry entry) {
        synchronized (entries) {
            entries.remove(entry);
        }
    }
}
