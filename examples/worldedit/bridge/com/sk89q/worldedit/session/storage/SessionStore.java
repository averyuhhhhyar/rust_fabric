// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session.storage;

import com.sk89q.worldedit.LocalSession;
import java.io.IOException;
import java.util.UUID;

/** The caller configures the loaded session and applies its defaults with postLoad. */
public interface SessionStore {
    LocalSession load(UUID id) throws IOException;
    void save(UUID id, LocalSession session) throws IOException;
}
