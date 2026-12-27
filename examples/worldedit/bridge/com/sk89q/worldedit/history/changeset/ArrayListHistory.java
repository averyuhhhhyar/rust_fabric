// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.history.changeset;

import com.sk89q.worldedit.history.change.Change;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;

public class ArrayListHistory implements ChangeSet {
    private final List<Change> changes = new ArrayList<>();
    private boolean recording = true;

    @Override public boolean isRecordingChanges() { return recording; }
    @Override public void setRecordChanges(boolean record) { recording = record; }
    @Override public int size() { return changes.size(); }

    @Override public void add(Change change) {
        Objects.requireNonNull(change);
        if (recording) changes.add(change);
    }

    @Override public Iterator<Change> backwardIterator() { return changes.reversed().iterator(); }
    @Override public Iterator<Change> forwardIterator() { return changes.iterator(); }
}
