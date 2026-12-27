// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.expression;

/** Synchronous calls back to the expression's JVM owner. */
public final class ExpressionBridge {
    private ExpressionBridge() {}

    public static long query(Object owner, int space, double x, double y, double z) {
        Expression expression = (Expression) owner;
        int type, data;
        switch (space) {
            case 0 -> {
                type = expression.getEnvironment().getBlockType(x, y, z);
                data = expression.getEnvironment().getBlockData(x, y, z);
            }
            case 1 -> {
                type = expression.getEnvironment().getBlockTypeAbs(x, y, z);
                data = expression.getEnvironment().getBlockDataAbs(x, y, z);
            }
            case 2 -> {
                type = expression.getEnvironment().getBlockTypeRel(x, y, z);
                data = expression.getEnvironment().getBlockDataRel(x, y, z);
            }
            default -> throw new IllegalArgumentException("Unknown expression query space");
        }
        return ((long) type << 32) | Integer.toUnsignedLong(data);
    }

    public static void fail(int kind, int position, String message) {
        throw switch (kind) {
            case 0 -> new LexerException(position, message);
            case 1 -> new ParserException(position, message);
            case 2 -> new EvaluationException(position, message);
            case 3 -> new ExpressionTimeoutException(message);
            default -> new ExpressionException(position, message);
        };
    }
}
