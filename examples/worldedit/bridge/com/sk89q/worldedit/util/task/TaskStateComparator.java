// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.task;

import java.util.Comparator;

public class TaskStateComparator implements Comparator<Task<?>> {
    @Override public int compare(Task<?> left, Task<?> right) {
        return left.getState().compareTo(right.getState());
    }
}
