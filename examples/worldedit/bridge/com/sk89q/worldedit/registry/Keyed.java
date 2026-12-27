// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry;

import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;

/** A registry entry. Older plugins may implement only getId(). */
public interface Keyed {
    @Deprecated(forRemoval = true)
    default String getId() { return id(); }

    @NonAbstractForCompatibility(delegateName = "getId", delegateParams = {})
    default String id() {
        DeprecationUtil.checkDelegatingOverride(getClass());
        return getId();
    }
}
