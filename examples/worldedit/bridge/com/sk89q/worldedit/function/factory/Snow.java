// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.factory;

import com.sk89q.worldedit.function.Contextual;
import com.sk89q.worldedit.function.EditContext;
import com.sk89q.worldedit.function.LayerFunction;
import com.sk89q.worldedit.function.block.SnowSimulator;

public class Snow implements Contextual<LayerFunction> {
    private final boolean stack;

    public Snow(boolean stack) { this.stack = stack; }

    @Override public LayerFunction createFromContext(EditContext context) {
        return new SnowSimulator(context.getDestination(), stack);
    }

    @Override public String toString() { return stack ? "snow stacker" : "snow"; }
}
