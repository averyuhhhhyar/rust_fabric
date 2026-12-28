// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.interpolation;

import com.sk89q.worldedit.math.Vector3;
import dev.rustfabric.worldedit.CurveMath;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Objects;

public class KochanekBartelsInterpolation implements Interpolation {
    // Two tangent triples, then three four-point windows and the segment origin.
    private static final int WIDTH = 45;
    private double[][] segments;
    private int scale;

    @SuppressWarnings("this-escape")
    public KochanekBartelsInterpolation() { setNodes(Collections.emptyList()); }

    private static double[] tangent(Node node) {
        return new double[]{node.getTension(), node.getBias(), node.getContinuity()};
    }

    private static Vector3 position(List<Node> nodes, int index) {
        if (index < 0) return nodes.get(0).getPosition();
        if (index >= nodes.size()) index = nodes.size() - 1;
        return nodes.get(index).getPosition();
    }

    @Override public void setNodes(List<Node> nodes) {
        int size = Objects.requireNonNull(nodes).size();
        segments = new double[size][];
        if (size == 0) return;
        double[] next = tangent(nodes.get(0));
        for (int base = 0; base < size;) {
            int count = Math.min(CurveRows.PAGE, size - base);
            double[] page = new double[count * WIDTH];
            for (int j = 0; j < count; ++j) {
                int i = base + j;
                int at = j * WIDTH;
                System.arraycopy(next, 0, page, at, 3);
                if (i + 1 < size) next = tangent(nodes.get(i + 1));
                System.arraycopy(next, 0, page, at + 3, 3);
                // Node.getPosition can be overridden. Preserve each coefficient's reads.
                for (int k = 0; k < 12; ++k) {
                    CurveRows.put(page, at + 6 + 3 * k, position(nodes, i - 1 + k % 4));
                }
                CurveRows.put(page, at + 42, position(nodes, i));
            }
            if (!CurveMath.fit(page)) throw new IllegalStateException("Invalid spline input");
            for (int j = 0; j < count; ++j) {
                segments[base + j] = Arrays.copyOfRange(page, j * WIDTH, j * WIDTH + 12);
            }
            base += count;
        }
        scale = nodes.size() - 1;
    }

    private void requireNodes() {
        if (segments == null) throw new IllegalStateException("Must call setNodes first.");
    }

    private Vector3 evaluate(double t, boolean derivative) {
        requireNodes();
        if (t > 1) return null;
        double scaled = t * scale;
        int index = (int) Math.floor(scaled);
        return CurveRows.sample(segments[index].clone(), scaled, index, scale, derivative);
    }

    @Override public Vector3 getPosition(double t) { return evaluate(t, false); }
    @Override public Vector3 get1stDerivative(double t) { return evaluate(t, true); }

    @Override public int getSegment(double t) {
        requireNodes();
        return t > 1 ? Integer.MAX_VALUE : (int) Math.floor(t * scale);
    }

    @Override public double arcLength(double a, double b) {
        requireNodes();
        if (a > b) return arcLength(b, a);
        return CurveRows.length((i, page, at) -> System.arraycopy(segments[i], 0, page, at, 12),
            true, a * scale, b * scale);
    }
}
