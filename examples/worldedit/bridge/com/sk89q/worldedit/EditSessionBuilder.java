// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Locatable;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.util.eventbus.EventBus;
import com.sk89q.worldedit.world.World;

public final class EditSessionBuilder {
    private final EventBus events;
    private World world;
    private Actor actor;
    private BlockBag bag;
    private int limit = -1;
    private boolean tracing;

    public boolean isTracing() { return tracing; }
    public EditSessionBuilder tracing(boolean enabled) {
        tracing = enabled;
        return this;
    }

    EditSessionBuilder(EventBus events) { this.events = events; }

    public World getWorld() { return world; }
    public Actor getActor() { return actor; }
    public BlockBag getBlockBag() { return bag; }
    public int getMaxBlocks() { return limit; }

    public EditSessionBuilder world(World world) { this.world = world; return this; }
    public EditSessionBuilder actor(Actor actor) { this.actor = actor; return this; }
    public EditSessionBuilder blockBag(BlockBag bag) { this.bag = bag; return this; }
    public EditSessionBuilder maxBlocks(int limit) { this.limit = limit; return this; }

    public <A extends Actor & Locatable> EditSessionBuilder locatableActor(A actor) {
        if (!(actor.getExtent() instanceof World current)) {
            throw new IllegalArgumentException(actor + " is not located in a World");
        }
        return world(current).actor(actor);
    }

    public EditSession build() { return new EditSession(events, world, limit, bag, actor, tracing); }
}
