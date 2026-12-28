// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.factory;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.extent.NullExtent;
import com.sk89q.worldedit.function.Contextual;
import com.sk89q.worldedit.function.EditContext;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.internal.expression.Expression;
import com.sk89q.worldedit.internal.expression.ExpressionException;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.Identity;
import com.sk89q.worldedit.math.transform.ScaleAndTranslateTransform;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.regions.NullRegion;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import dev.rustfabric.worldedit.FormulaSpace;
import java.util.List;
import java.util.Objects;

public class Deform implements Contextual<Operation> {
    public enum Mode { RAW_COORD, OFFSET, UNIT_CUBE }

    private final Expression expression;
    private Extent destination;
    private Region region;
    private Mode mode;
    private Vector3 offset = Vector3.ZERO;

    public Deform(String code) { this(new NullExtent(), new NullRegion(), code); }
    public Deform(String code, Mode mode) { this(new NullExtent(), new NullRegion(), code, mode); }
    public Deform(Extent destination, Region region, String code) {
        this(destination, region, code, Mode.UNIT_CUBE);
    }

    public Deform(Extent destination, Region region, String code, Mode mode) {
        this.destination = Objects.requireNonNull(destination, "destination");
        this.region = Objects.requireNonNull(region, "region");
        this.mode = Objects.requireNonNull(mode, "mode");
        expression = Expression.compile(Objects.requireNonNull(code, "expression"), "x", "y", "z");
        expression.optimize();
    }

    public Extent getDestination() { return destination; }
    public void setDestination(Extent value) { destination = Objects.requireNonNull(value, "destination"); }
    public Region getRegion() { return region; }
    public void setRegion(Region value) { region = Objects.requireNonNull(value, "region"); }
    public Mode getMode() { return mode; }
    public void setMode(Mode value) { mode = Objects.requireNonNull(value, "mode"); }
    public Vector3 getOffset() { return offset; }
    public void setOffset(Vector3 value) { offset = Objects.requireNonNull(value, "offset"); }
    @Override public String toString() { return "deformation of " + expression.getSource(); }

    private static Transform unitCube(Region bounds) {
        var a = bounds.getMinimumPoint();
        var b = bounds.getMaximumPoint();
        double[] frame = {a.x(), a.y(), a.z(), b.x(), b.y(), b.z()};
        if (!FormulaSpace.normalize(frame)) throw new IllegalStateException("Invalid deformation frame");
        return new ScaleAndTranslateTransform(Vector3.at(frame[0], frame[1], frame[2]),
                Vector3.at(frame[3], frame[4], frame[5]));
    }

    @Override public Operation createFromContext(EditContext context) {
        var target = Objects.requireNonNullElse(context.getRegion(), region);
        Transform transform = switch (mode) {
            case UNIT_CUBE -> unitCube(target);
            case RAW_COORD -> new Identity();
            case OFFSET -> new ScaleAndTranslateTransform(offset, Vector3.ONE);
        };
        var session = context.getSession();
        // The context chooses the active edit even when the factory has a destination.
        return new Execution(context.getDestination(), target, transform, expression,
                session == null ? WorldEdit.getInstance().getConfiguration().calculationTimeout : session.getTimeout());
    }

    private record Execution(Extent destination, Region region, Transform frame, Expression expression, int timeout)
            implements Operation {
        @Override public Operation resume(RunContext run) throws WorldEditException {
            var edit = (EditSession) destination;
            try {
                edit.deformRegion(region, frame, expression, timeout, edit.getWorld(), frame);
                return null;
            } catch (ExpressionException failure) {
                throw new RuntimeException("Failed to execute expression", failure);
            }
        }

        @Override public void cancel() {}

        @Override public Iterable<Component> getStatusMessages() {
            return List.of(TranslatableComponent.of("worldedit.operation.deform.expression",
                    TextComponent.of(expression.getSource()).color(TextColor.LIGHT_PURPLE)));
        }
    }
}
