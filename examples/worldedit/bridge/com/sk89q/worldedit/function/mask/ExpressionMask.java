// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.internal.expression.EvaluationException;
import com.sk89q.worldedit.internal.expression.Expression;
import com.sk89q.worldedit.internal.expression.ExpressionException;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.shape.WorldEditExpressionEnvironment;
import java.util.Objects;
import java.util.function.IntSupplier;

public class ExpressionMask extends AbstractMask {
    private final Expression expression;
    private final IntSupplier timeout;

    public ExpressionMask(String source) throws ExpressionException {
        this(Expression.compile(Objects.requireNonNull(source), "x", "y", "z"));
    }

    public ExpressionMask(Expression expression) { this(expression, null); }

    public ExpressionMask(Expression expression, IntSupplier timeout) {
        this.expression = Objects.requireNonNull(expression);
        this.timeout = timeout;
    }

    @Override public boolean test(BlockVector3 point) {
        try {
            if (expression.getEnvironment() instanceof WorldEditExpressionEnvironment world) {
                world.setCurrentBlock(point.toVector3());
            }
            double[] coordinates = {point.x(), point.y(), point.z()};
            return (timeout == null ? expression.evaluate(coordinates)
                : expression.evaluate(coordinates, timeout.getAsInt())) > 0;
        } catch (EvaluationException failure) {
            return false;
        }
    }

    @Override public Mask2D toMask2D() {
        return new ExpressionMask2D(expression, timeout);
    }
}
