// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.util.Identifiable;

/** Identity and lifecycle information safe to retain independently of an actor. */
public interface SessionKey extends Identifiable {
    String getName();
    boolean isActive();
    boolean isPersistent();
}
