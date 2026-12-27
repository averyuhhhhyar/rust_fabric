// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.util.auth.Subject;

public interface SessionOwner extends Subject {
    SessionKey getSessionKey();
}
