// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.convolution;

public class GaussianKernel extends Kernel {
    public GaussianKernel(int radius, double sigma) {
        super(radius, true, sigma);
    }
}
