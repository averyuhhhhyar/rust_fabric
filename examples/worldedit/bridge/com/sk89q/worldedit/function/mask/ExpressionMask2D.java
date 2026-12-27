// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.internal.expression.EvaluationException;
import com.sk89q.worldedit.internal.expression.Expression;
import com.sk89q.worldedit.internal.expression.ExpressionException;
import com.sk89q.worldedit.math.BlockVector2;
import java.util.Objects;
import java.util.function.IntSupplier;

public class ExpressionMask2D extends AbstractMask2D {
    private final Expression expression;
    private final IntSupplier timeout;

    public ExpressionMask2D(String source) throws ExpressionException {
        this(Expression.compile(Objects.requireNonNull(source), "x", "z"));
    }

    public ExpressionMask2D(Expression expression) { this(expression, null); }

    public ExpressionMask2D(Expression expression, IntSupplier timeout) {
        this.expression = Objects.requireNonNull(expression);
        this.timeout = timeout;
    }

    @Override public boolean test(BlockVector2 point) {
        try {
            double[] coordinates = {point.x(), 0, point.z()};
            // WorldEdit 7.4.7-beta-01 requires a non-null supplier here but uses
            // the default timeout. Keep the null failure on the Java side.
            Objects.requireNonNull(timeout);
            return expression.evaluate(coordinates) > 0;
        } catch (EvaluationException failure) {
            return false;
        }
    }
}
