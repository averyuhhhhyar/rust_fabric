// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.task;

import com.google.common.util.concurrent.ListenableFuture;
import com.sk89q.worldedit.util.task.progress.ProgressObservable;
import java.util.Date;
import java.util.UUID;

public interface Task<V> extends ListenableFuture<V>, ProgressObservable {
    enum State { SCHEDULED, CANCELLED, RUNNING, FAILED, SUCCEEDED }

    UUID getUniqueId();
    String getName();
    Object getOwner();
    State getState();
    Date getCreationDate();
}
