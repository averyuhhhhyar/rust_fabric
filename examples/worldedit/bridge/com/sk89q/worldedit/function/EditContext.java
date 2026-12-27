// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.regions.Region;
import java.util.Objects;

/** Mutable bindings supplied to an operation factory by the calling editor. */
public class EditContext {
    private Extent destination;
    private Region region;
    private Pattern fill;
    private LocalSession session;

    public Extent getDestination() { return destination; }
    public void setDestination(Extent destination) { this.destination = Objects.requireNonNull(destination, "destination"); }
    public Region getRegion() { return region; }
    public void setRegion(Region region) { this.region = region; }
    public Pattern getFill() { return fill; }
    public void setFill(Pattern fill) { this.fill = fill; }
    public LocalSession getSession() { return session; }
    public void setSession(LocalSession session) { this.session = session; }
}
