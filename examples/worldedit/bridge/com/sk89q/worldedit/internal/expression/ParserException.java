// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.expression;

@SuppressWarnings("serial")
public class ParserException extends ExpressionException {
    public ParserException(int position) {
        super(position, prefix(position));
    }

    public ParserException(int position, String message) {
        super(position, prefix(position) + ": " + message);
    }

    public ParserException(int position, Throwable cause) {
        super(position, prefix(position), cause);
    }

    public ParserException(int position, String message, Throwable cause) {
        super(position, prefix(position) + ": " + message, cause);
    }

    private static String prefix(int position) {
        return position < 0 ? "Parser error" : "Parser error at " + (position + 1);
    }
}
