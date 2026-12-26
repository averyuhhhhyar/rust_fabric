// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

import dev.rustfabric.worldedit.SideEffects;
import java.util.Locale;

/** Keep ordinal values aligned with the Rust side-effect table. */
public enum SideEffect {
    LIGHTING, NEIGHBORS, UPDATE, VALIDATION, ENTITY_AI, EVENTS, POI_UPDATE, NETWORK;

    private static final int EXPOSED = SideEffects.exposed();
    private final String nameKey = "worldedit.sideeffect." + name().toLowerCase(Locale.ROOT);
    private final String description = nameKey + ".description";

    public String getDisplayName() { return nameKey; }
    public String getDescription() { return description; }
    public State getDefaultValue() { return SideEffectSet.defaults().getState(this); }
    public boolean isExposed() { return (EXPOSED & (1 << ordinal())) != 0; }

    public enum State {
        OFF, ON, DELAYED;

        private final String nameKey = "worldedit.sideeffect.state." + name().toLowerCase(Locale.ROOT);
        public String getDisplayName() { return nameKey; }
    }
}
