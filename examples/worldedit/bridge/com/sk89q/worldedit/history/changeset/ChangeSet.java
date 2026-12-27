// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.history.changeset;

import com.sk89q.worldedit.history.change.Change;
import java.util.Iterator;

public interface ChangeSet {
    void add(Change change);
    boolean isRecordingChanges();
    void setRecordChanges(boolean record);
    Iterator<Change> backwardIterator();
    Iterator<Change> forwardIterator();
    int size();
}
