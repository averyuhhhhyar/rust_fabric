// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math;

import dev.rustfabric.worldedit.ScalarMath;

public final class MathUtils {
    public static final double SAFE_MIN = Double.MIN_NORMAL;

    private MathUtils() {}

    public static int divisorMod(int value, int divisor) {
        return ScalarMath.divisor_mod(value, divisor);
    }

    public static double dSin(double degrees) {
        return ScalarMath.angle(degrees, Math.sin(Math.toRadians(degrees)), false);
    }

    public static double dCos(double degrees) {
        return ScalarMath.angle(degrees, Math.cos(Math.toRadians(degrees)), true);
    }

    public static double roundHalfUp(double value) {
        return ScalarMath.round_half_up(value);
    }
}
