// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.gamemode;

public final class GameModes {
    public static final GameMode SURVIVAL = register(new GameMode("survival"));
    public static final GameMode CREATIVE = register(new GameMode("creative"));
    public static final GameMode ADVENTURE = register(new GameMode("adventure"));
    public static final GameMode SPECTATOR = register(new GameMode("spectator"));

    private GameModes() {}

    public static GameMode register(GameMode value) {
        return GameMode.REGISTRY.register(value.id(), value);
    }

    public static GameMode get(String id) { return GameMode.REGISTRY.get(id); }
}
