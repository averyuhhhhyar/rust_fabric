// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.expression;

import com.google.common.collect.ImmutableList;
import com.sk89q.worldedit.WorldEdit;
import dev.rustfabric.worldedit.Expressions;

import java.util.Objects;

/** WorldEdit's mutable expression facade. Rust compiles and evaluates the program. */
public class Expression {
    private final String source;
    private final String parameters;
    private final ImmutableList<String> arguments;
    private final SlotTable slots;
    private ExpressionEnvironment environment;
    private boolean optimize;

    public static Expression compile(String source, String... variables) throws ExpressionException {
        return new Expression(source, variables);
    }

    private Expression(String source, String[] variables) {
        this.source = Objects.requireNonNull(source, "Expression cannot be null.");
        if (source.isEmpty()) throw new IllegalArgumentException("Expression cannot be empty string.");
        arguments = ImmutableList.copyOf(variables);
        var encoded = new StringBuilder();
        for (String name : arguments) {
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
        if (values.length > arguments.size()) {
            // WorldEdit binds each valid argument before discovering the first extra one.
            // Do not execute the program or change slots for any later argument.
            for (int i = 0; i < values.length; i++) {
                slots.getVariable(arguments.get(i)).orElseThrow().setValue(values[i]);
            }
        }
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
