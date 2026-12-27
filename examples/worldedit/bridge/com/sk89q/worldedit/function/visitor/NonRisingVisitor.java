// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.visitor;

import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.mask.Mask;

public class NonRisingVisitor extends RecursiveVisitor {
    @SuppressWarnings("this-escape")
    public NonRisingVisitor(Mask mask, RegionFunction function) {
        super(mask, function);
        nonRising(getDirections());
    }
}
