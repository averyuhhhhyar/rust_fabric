// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.convolution;

public class LinearKernel extends Kernel {
    public LinearKernel(int radius) {
        super(radius, false, 0);
    }
}
