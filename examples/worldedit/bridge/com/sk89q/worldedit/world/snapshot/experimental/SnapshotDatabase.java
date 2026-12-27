// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot.experimental;

import java.io.IOException;
import java.net.URI;
import java.util.Comparator;
import java.util.Optional;
import java.util.stream.Stream;

public interface SnapshotDatabase {
    String getScheme();
    Optional<Snapshot> getSnapshot(URI name) throws IOException;
    Stream<SnapshotInfo> getSnapshotInfos(String worldName) throws IOException;

    default Optional<Snapshot> getSnapshot(SnapshotInfo info) throws IOException {
        return getSnapshot(info.getName());
    }

    default Stream<SnapshotInfo> getSnapshotInfosNewestFirst(String worldName) throws IOException {
        return getSnapshotInfos(worldName).sorted(Comparator.reverseOrder());
    }

    default Stream<SnapshotInfo> getSnapshotInfosOldestFirst(String worldName) throws IOException {
        return getSnapshotInfos(worldName).sorted();
    }
}
