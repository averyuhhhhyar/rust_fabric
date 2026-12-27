// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot.experimental;

import java.net.URI;
import java.time.ZonedDateTime;
import java.util.Objects;

public final class SnapshotInfo implements Comparable<SnapshotInfo> {
    private final URI name;
    private final ZonedDateTime dateTime;

    public static SnapshotInfo create(URI name, ZonedDateTime dateTime) {
        return new SnapshotInfo(name, dateTime);
    }

    private SnapshotInfo(URI name, ZonedDateTime dateTime) {
        this.name = name;
        this.dateTime = dateTime;
    }

    public URI getName() { return name; }
    public ZonedDateTime getDateTime() { return dateTime; }

    public String getDisplayName() {
        return name.getScheme().equals("snapfs") ? name.getSchemeSpecificPart() : name.toString();
    }

    @Override
    public int compareTo(SnapshotInfo other) {
        int order = dateTime.compareTo(other.dateTime);
        return order != 0 ? order : name.compareTo(other.name);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof SnapshotInfo info
            && Objects.equals(name, info.name) && Objects.equals(dateTime, info.dateTime);
    }

    @Override
    public int hashCode() { return Objects.hash(name, dateTime); }

    @Override
    public String toString() { return "SnapshotInfo{name='" + name + "',date=" + dateTime + "}"; }
}
