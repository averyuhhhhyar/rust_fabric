// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.interpolation;

import com.sk89q.worldedit.math.Vector3;
import dev.rustfabric.worldedit.CurveMath;

/** Keep plugin control point access ordered while bounding the native transfer. */
final class CurveRows {
    static final int PAGE = 128;

    private CurveRows() {}

    static void put(double[] page, int at, Vector3 point) {
        page[at] = point.x();
        page[at + 1] = point.y();
        page[at + 2] = point.z();
    }

    static Vector3 sample(double[] row, double scaled, int index, int scale, boolean derivative) {
        if (!CurveMath.sample(row, scaled, index, scale, derivative)) {
            throw new IllegalStateException("Invalid spline segment");
        }
        return Vector3.at(row[0], row[1], row[2]);
    }

    interface Source {
        void copy(int index, double[] page, int offset);
    }

    static double length(Source source, boolean cubic, double start, double end) {
        int width = cubic ? 12 : 6;
        int first = (int) Math.floor(start);
        int last = (int) Math.floor(end);
        double sum = 0;
        for (long i = first; i <= last; i += PAGE) {
            int count = (int) Math.min(PAGE, last - i + 1);
            double[] page = new double[width * count];
            for (int j = 0; j < count; ++j) {
                source.copy((int) (i + j), page, width * j);
            }
            sum = CurveMath.integrate(page, cubic,
                i == first ? start - first : 0, i + count - 1 == last ? end - last : 1, sum);
        }
        return sum;
    }
}
