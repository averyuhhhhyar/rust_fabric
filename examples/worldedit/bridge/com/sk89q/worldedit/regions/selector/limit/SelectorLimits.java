// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.selector.limit;

import java.util.Optional;

public interface SelectorLimits {
    Optional<Integer> getPolygonVertexLimit();
    Optional<Integer> getPolyhedronVertexLimit();
}
