// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.expression;

import com.sk89q.worldedit.WorldEdit;
import dev.rustfabric.worldedit.Expressions;

import java.util.Objects;

/** WorldEdit's mutable expression facade. Rust compiles and evaluates the program. */
public class Expression {
    private final String source;
    private final String parameters;
    private final int arguments;
    private final SlotTable slots;
    private ExpressionEnvironment environment;
    private boolean optimize;

    public static Expression compile(String source, String... variables) throws ExpressionException {
        return new Expression(source, variables);
    }

    private Expression(String source, String[] variables) {
        this.source = Objects.requireNonNull(source, "Expression cannot be null.");
        if (source.isEmpty()) throw new IllegalArgumentException("Expression cannot be empty string.");
        arguments = variables.length;
        var encoded = new StringBuilder();
        for (String name : variables) {
            encoded.append(name.codePointCount(0, name.length())).append(':').append(name);
        }
        parameters = encoded.toString();
        String locals = Expressions.compile(source, parameters);
        slots = new SlotTable(variables, locals);
    }

    public void optimize() {
        optimize = true;
    }

    public double evaluate(double... values) throws EvaluationException {
        return evaluate(values, WorldEdit.getInstance().getConfiguration().calculationTimeout);
    }

    public double evaluate(double[] values, int timeout) throws EvaluationException {
        if (values.length > arguments) throw new IndexOutOfBoundsException(arguments);
        return Expressions.evaluate(source, parameters, slots.storage, values, this, timeout, optimize);
    }

    public String getSource() {
        return source;
    }

    public SlotTable getSlots() {
        return slots;
    }

    public ExpressionEnvironment getEnvironment() {
        return environment;
    }

    public void setEnvironment(ExpressionEnvironment environment) {
        this.environment = environment;
    }
}
