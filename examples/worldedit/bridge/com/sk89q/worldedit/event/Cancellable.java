// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.event;

public interface Cancellable {
    boolean isCancelled();
    void setCancelled(boolean cancelled);
}
