// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import java.util.Collection;

public interface MultiUserPlatform extends Platform {
    Collection<Actor> getConnectedUsers();
}
