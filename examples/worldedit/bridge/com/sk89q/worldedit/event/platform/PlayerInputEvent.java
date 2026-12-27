// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.event.platform;

import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.Cancellable;
import com.sk89q.worldedit.event.Event;
import java.util.Objects;

public class PlayerInputEvent extends Event implements Cancellable {
    private final Player player;
    private final InputType input;
    private boolean cancelled;

    public PlayerInputEvent(Player player, InputType input) {
        this.player = Objects.requireNonNull(player);
        this.input = Objects.requireNonNull(input);
    }

    public Player getPlayer() { return player; }
    public InputType getInputType() { return input; }
    @Override public boolean isCancelled() { return cancelled; }
    @Override public void setCancelled(boolean value) { cancelled = value; }
}
