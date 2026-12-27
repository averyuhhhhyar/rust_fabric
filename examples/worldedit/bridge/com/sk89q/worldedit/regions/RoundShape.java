// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import dev.rustfabric.worldedit.RoundGeometry;
import java.math.BigDecimal;
import java.math.RoundingMode;

/** Adapt the two public region types to the same Rust geometry as command
 * selections. Stored radii include the half block at the boundary. */
record RoundShape(BlockVector3 center, int ceiling, Vector3 radius) {
    private static boolean half(double n) {
        return n == (int) (n - 0.5) + 0.5;
    }

    static long volume(double x, double y, double z, boolean cylinder) {
        if (half(x) && half(z) && (cylinder || half(y))) {
            int vertical = cylinder ? (int) y : (int) (y - 0.5);
            return RoundGeometry.volume((int) (x - 0.5), vertical, (int) (z - 0.5), cylinder);
        }
        // Only the public API accepts fractional or out-of-int radii. Retain
        // Java's shortest decimal conversion and low 64 bits after flooring.
        return BigDecimal.valueOf(cylinder ? Math.PI : (4.0 / 3.0) * Math.PI)
            .multiply(BigDecimal.valueOf(x)).multiply(BigDecimal.valueOf(y))
            .multiply(BigDecimal.valueOf(z)).setScale(0, RoundingMode.FLOOR).longValue();
    }

    static RoundShape resize(BlockVector3 center, int ceiling, Vector3 radius,
                             boolean cylinder, boolean contract, BlockVector3[] changes)
            throws RegionOperationException {
        int[] frame = new int[Math.addExact(4, Math.multiplyExact(3, changes.length))];
        frame[0] = center.x();
        frame[1] = center.y();
        frame[2] = center.z();
        frame[3] = ceiling;
        int i = 4;
        for (var delta : changes) {
            frame[i++] = delta.x();
            frame[i++] = delta.y();
            frame[i++] = delta.z();
        }
        double[] radii = {radius.x(), radius.y(), radius.z()};
        int result = RoundGeometry.resize(cylinder, contract, frame, radii);
        if (result == 1) {
            throw new RegionOperationException(TranslatableComponent.of(cylinder
                ? "worldedit.selection.cylinder.error.even-horizontal"
                : "worldedit.selection.ellipsoid.error.even-horizontal"));
        }
        if (result != 0) throw new IllegalStateException("Invalid round region resize frame");
        return new RoundShape(BlockVector3.at(frame[0], frame[1], frame[2]), frame[3],
            Vector3.at(radii[0], radii[1], radii[2]));
    }
}
