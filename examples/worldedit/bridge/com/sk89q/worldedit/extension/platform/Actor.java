// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.session.SessionOwner;
import com.sk89q.worldedit.util.Identifiable;
import com.sk89q.worldedit.util.auth.Subject;
import com.sk89q.worldedit.util.formatting.text.Component;

/** Actor operations used by placement and selection limits. */
public interface Actor extends Identifiable, SessionOwner, Subject {
    String getName();
    boolean isPlayer();
    void print(Component message);
}
