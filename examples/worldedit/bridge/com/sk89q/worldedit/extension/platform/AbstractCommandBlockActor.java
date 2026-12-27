// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.util.Location;

public abstract class AbstractCommandBlockActor extends AbstractNonPlayerActor implements Locatable {
    protected static final String UUID_PREFIX = "CMD";
    private final Location origin;

    public AbstractCommandBlockActor(Location location) { origin = location; }

    @Override public Location getLocation() { return origin; }
    @Override public Extent getExtent() { return origin.getExtent(); }
    @Override public boolean setLocation(Location location) { return false; }
}
