// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

import com.google.common.annotations.Beta;
import org.enginehub.linbus.tree.LinCompoundTag;

/** The platform upgrades data using an identity token and the original data version. */
@Beta
public interface DataFixer {
    final class FixType<T> {
        private FixType() {}
    }

    final class FixTypes {
        private FixTypes() {}

        public static final FixType<LinCompoundTag> CHUNK = new FixType<>();
        public static final FixType<LinCompoundTag> BLOCK_ENTITY = new FixType<>();
        public static final FixType<LinCompoundTag> ENTITY = new FixType<>();
        public static final FixType<String> BLOCK_STATE = new FixType<>();
        public static final FixType<String> BIOME = new FixType<>();
        public static final FixType<String> ITEM_TYPE = new FixType<>();
    }

    default <T> T fixUp(FixType<T> type, T original) {
        return fixUp(type, original, -1);
    }

    <T> T fixUp(FixType<T> type, T original, int srcVer);
}
