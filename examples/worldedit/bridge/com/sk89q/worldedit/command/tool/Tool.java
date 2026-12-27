// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.extension.platform.Actor;

public interface Tool {
    boolean canUse(Actor actor);
}
