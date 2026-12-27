// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.task.progress;

import dev.rustfabric.worldedit.TaskProgress;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;

public class ProgressIterator<V> implements Iterator<V>, ProgressObservable {
    private final Iterator<V> input;
    private final int size;
    private int visited;
    private double progress;
    private boolean changed = true;

    private ProgressIterator(Iterator<V> input, int size) {
        this.input = Objects.requireNonNull(input);
        this.size = size;
    }

    public static <V> ProgressIterator<V> create(Iterator<V> iterator, int count) {
        return new ProgressIterator<>(iterator, count);
    }

    public static <V> ProgressIterator<V> create(List<V> list) {
        return create(list.iterator(), list.size());
    }

    @Override public boolean hasNext() { return input.hasNext(); }
    @Override public void remove() { input.remove(); }

    @Override public V next() {
        V result = input.next();
        visited++;
        changed = true;
        return result;
    }

    @Override public Progress getProgress() {
        // No native call during iteration, and repeated reads of one
        // position are separate snapshots of the same fraction.
        if (changed) {
            progress = TaskProgress.fraction(visited, size);
            changed = false;
        }
        return Progress.of(progress);
    }
}
