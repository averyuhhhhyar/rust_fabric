// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.util.formatting.text.Component;

public class RegionOperationException extends WorldEditException {
    private static final long serialVersionUID = 1L;

    @Deprecated
    public RegionOperationException(String message) { super(message); }
    public RegionOperationException(Component message) { super(message); }
}
