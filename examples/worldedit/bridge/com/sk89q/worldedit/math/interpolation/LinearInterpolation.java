// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.interpolation;

import com.sk89q.worldedit.math.Vector3;
import java.util.List;
import java.util.Objects;

/** Linear segments read the caller's live list, even at an exact node boundary. */
public class LinearInterpolation implements Interpolation {
    private List<Node> nodes;

    @Override public void setNodes(List<Node> nodes) {
        this.nodes = Objects.requireNonNull(nodes);
    }

    private void requireNodes() {
        if (nodes == null) throw new IllegalStateException("Must call setNodes first.");
    }

    private void copy(int i, double[] page, int offset) {
        Vector3 from = nodes.get(i).getPosition();
        Vector3 to = nodes.get(i + 1).getPosition();
        CurveRows.put(page, offset, from);
        CurveRows.put(page, offset + 3, to);
    }

    private Vector3 evaluate(double t, boolean derivative) {
        requireNodes();
        if (t > 1) return null;
        int scale = nodes.size() - 1;
        double scaled = scale * t;
        int index = (int) Math.floor(scaled);
        double[] row = new double[6];
        copy(index, row, 0);
        return CurveRows.sample(row, scaled, index, scale, derivative);
    }

    @Override public Vector3 getPosition(double t) { return evaluate(t, false); }
    @Override public Vector3 get1stDerivative(double t) { return evaluate(t, true); }

    @Override public int getSegment(double t) {
        requireNodes();
        return t > 1 ? Integer.MAX_VALUE : (int) Math.floor(t * (nodes.size() - 1));
    }

    @Override public double arcLength(double a, double b) {
        requireNodes();
        if (a > b) return arcLength(b, a);
        return CurveRows.length(this::copy, false, a * (nodes.size() - 1), b * (nodes.size() - 1));
    }
}
