// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.event.extent;

import com.sk89q.worldedit.EditSession.Stage;
import com.sk89q.worldedit.event.Event;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.extent.TracingExtent;
import com.sk89q.worldedit.world.World;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** A separate event at each boundary lets listeners wrap the current extent. */
public class EditSessionEvent extends Event {
    private final World world;
    private final Actor actor;
    private final int maxBlocks;
    private final Stage stage;
    private Extent extent;
    private boolean tracing;
    private List<TracingExtent> wrappers;

    public EditSessionEvent(World world, Actor actor, int maxBlocks, Stage stage) {
        this.world = world;
        this.actor = actor;
        this.maxBlocks = maxBlocks;
        this.stage = stage;
    }

    public Actor getActor() { return actor; }
    public World getWorld() { return world; }
    public int getMaxBlocks() { return maxBlocks; }
    public Stage getStage() { return stage; }
    public Extent getExtent() { return extent; }
    public void setTracing(boolean enabled) { tracing = enabled; }
    public List<TracingExtent> getTracingExtents() {
        if (wrappers == null) wrappers = new ArrayList<>();
        return wrappers;
    }

    public void setExtent(Extent extent) {
        Objects.requireNonNull(extent);
        if (tracing && this.extent != extent) {
            var wrapper = new TracingExtent(extent);
            getTracingExtents().add(wrapper);
            this.extent = wrapper;
        } else {
            this.extent = extent;
        }
    }

    public EditSessionEvent clone(Stage stage) { return new EditSessionEvent(world, actor, maxBlocks, stage); }
}
