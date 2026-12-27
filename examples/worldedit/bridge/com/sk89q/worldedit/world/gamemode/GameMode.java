// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.gamemode;

import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.Registry;

public record GameMode(String id) implements Keyed {
    public static final Registry<GameMode> REGISTRY = new Registry<>("game mode", "game_mode");

    public String getName() { return id; }
    @Override public String toString() { return id; }
}
