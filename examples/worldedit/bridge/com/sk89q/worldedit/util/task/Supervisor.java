// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.task;

import java.util.List;

public interface Supervisor {
    List<Task<?>> getTasks();
    void monitor(Task<?> task);
}
