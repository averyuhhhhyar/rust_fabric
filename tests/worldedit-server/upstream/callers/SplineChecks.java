// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.interpolation.Interpolation;
import com.sk89q.worldedit.math.interpolation.KochanekBartelsInterpolation;
import com.sk89q.worldedit.math.interpolation.LinearInterpolation;
import com.sk89q.worldedit.math.interpolation.Node;
import com.sk89q.worldedit.math.interpolation.ReparametrisingInterpolation;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Supplier;

public final class SplineChecks {
    private SplineChecks() {}

    private static String format(Object value) {
        if (value instanceof Vector3 p) return format(p.x()) + "," + format(p.y()) + "," + format(p.z());
        return value instanceof Double d ? Double.toHexString(d) : String.valueOf(value);
    }

    private static void emit(String id, Object... values) {
        StringBuilder output = new StringBuilder("RF_RESULT ").append(id);
        for (Object value : values) output.append(' ').append(format(value));
        System.out.println(output);
    }

    private static String attempt(Supplier<?> action) {
        try {
            return format(action.get());
        } catch (RuntimeException failure) {
            return failure.getClass().getSimpleName();
        }
    }

    static final class ChangingPoint extends Node {
        int reads;
        @Override public Vector3 getPosition() {
            return Vector3.at(++reads, 1, -reads);
        }
    }

    static final class Trace extends LinearInterpolation {
        final List<Double> calls = new ArrayList<>();
        @Override public double arcLength(double a, double b) {
            calls.add(b);
            return b == 1 ? 5 : 5 * b * b;
        }
    }

    public static void main(String[] args) {
        Node pivot = new Node(Vector3.at(2, 5.75, -2));
        pivot.setContinuity(-0.75);
        pivot.setTension(0.31);
        pivot.setBias(0.15);
        Node other = new Node(pivot);
        other.setPosition(Vector3.at(-9, 4, 8.25));
        other.setBias(-0.3);
        var nodes = List.of(new Node(), pivot, other, new Node(Vector3.at(4, -7, 8)));
        Interpolation spline = new KochanekBartelsInterpolation();
        Interpolation line = new LinearInterpolation();
        emit("initial", attempt(() -> line.getSegment(1)), attempt(() -> spline.getPosition(0)));
        spline.setNodes(nodes);
        line.setNodes(nodes);
        emit("node", pivot.getPosition(), other.getTension(), other.getBias(), other.getContinuity());
        emit("position", spline.getPosition(.16), spline.getPosition(.42), spline.getPosition(.97));
        emit("derivative", spline.get1stDerivative(.42), spline.get1stDerivative(1));
        emit("length", spline.arcLength(0, 1), spline.arcLength(.87, .22), spline.arcLength(.5, .5));
        emit("bounds", spline.getPosition(1), spline.getPosition(1.01), spline.getSegment(-.1),
            spline.getSegment(1.01), spline.getPosition(Double.NaN));
        emit("linear", line.getPosition(.37), line.get1stDerivative(.98), line.arcLength(.89, .09));
        emit("endpoint", line.getSegment(1), attempt(() -> line.getPosition(1)),
            attempt(() -> line.arcLength(0, 1)), line.get1stDerivative(1.1));
        pivot.setPosition(Vector3.ONE);
        emit("mutation", line.getPosition(.2), spline.getPosition(.2));
        var mapped = new ReparametrisingInterpolation(spline);
        mapped.setNodes(nodes);
        emit("distance", mapped.getBaseInterpolation() == spline, mapped.getPosition(.3),
            mapped.get1stDerivative(.72), mapped.arcLength(.1, .77), mapped.getSegment(.4));
        emit("outside", mapped.getPosition(2), mapped.getSegment(2), attempt(() -> mapped.getPosition(-.1)));
        ChangingPoint point = new ChangingPoint();
        spline.setNodes(List.of(point, pivot, point));
        emit("reads", point.reads, spline.getPosition(.56), spline.get1stDerivative(.01));
        Trace trace = new Trace();
        var traced = new ReparametrisingInterpolation(trace);
        traced.setNodes(nodes);
        emit("cache", traced.getPosition(.25), traced.getPosition(.25), traced.getSegment(.63), trace.calls);
        List<Node> many = new ArrayList<>();
        for (int i = 0; i < 260; ++i) many.add(nodes.get(i % 4));
        spline.setNodes(many);
        line.setNodes(many);
        emit("pages", spline.getPosition(.5), spline.arcLength(.01, .99), line.arcLength(.01, .99));
        spline.setNodes(List.of(new Node()));
        emit("singleton", spline.getPosition(1), spline.arcLength(0, 1), spline.get1stDerivative(.5));
    }
}
