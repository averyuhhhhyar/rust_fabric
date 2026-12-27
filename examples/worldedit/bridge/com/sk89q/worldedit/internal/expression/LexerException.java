// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.expression;

@SuppressWarnings("serial")
public class LexerException extends ExpressionException {
    public LexerException(int position) {
        super(position, prefix(position));
    }

    public LexerException(int position, String message) {
        super(position, prefix(position) + ": " + message);
    }

    public LexerException(int position, Throwable cause) {
        super(position, prefix(position), cause);
    }

    public LexerException(int position, String message, Throwable cause) {
        super(position, prefix(position) + ": " + message, cause);
    }

    private static String prefix(int position) {
        return position < 0 ? "Lexer error" : "Lexer error at " + (position + 1);
    }
}
