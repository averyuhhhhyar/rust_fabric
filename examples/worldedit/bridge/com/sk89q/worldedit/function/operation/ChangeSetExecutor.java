// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.operation;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.history.UndoContext;
import com.sk89q.worldedit.history.change.Change;
import com.sk89q.worldedit.history.changeset.ChangeSet;
import java.util.Iterator;
import java.util.Objects;

public class ChangeSetExecutor implements Operation {
    public enum Type { UNDO, REDO }

    private final Iterator<Change> changes;
    private final Type type;
    private final UndoContext context;

    private ChangeSetExecutor(Iterator<Change> changes, Type type, UndoContext context) {
        this.changes = changes;
        this.type = type;
        this.context = Objects.requireNonNull(context);
    }

    public static ChangeSetExecutor createUndo(ChangeSet changes, UndoContext context) {
        return new ChangeSetExecutor(changes.backwardIterator(), Type.UNDO, context);
    }

    public static ChangeSetExecutor createRedo(ChangeSet changes, UndoContext context) {
        return new ChangeSetExecutor(changes.forwardIterator(), Type.REDO, context);
    }

    @Override public Operation resume(RunContext run) throws WorldEditException {
        while (changes.hasNext()) {
            var change = changes.next();
            if (type == Type.UNDO) change.undo(context);
            else change.redo(context);
        }
        return null;
    }

    @Override public void cancel() {}
}
