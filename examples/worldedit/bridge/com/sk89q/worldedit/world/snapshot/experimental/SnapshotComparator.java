// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot.experimental;

import java.util.Comparator;

public class SnapshotComparator {
    private static final Comparator<Snapshot> INSTANCE = Comparator.comparing(Snapshot::getInfo);

    private SnapshotComparator() {}

    public static Comparator<Snapshot> getInstance() { return INSTANCE; }
}
