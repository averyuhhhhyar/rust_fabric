// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function;

@FunctionalInterface
public interface Contextual<T> {
    T createFromContext(EditContext context);
}
