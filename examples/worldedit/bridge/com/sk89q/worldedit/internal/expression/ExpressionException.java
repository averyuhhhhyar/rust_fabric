// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.expression;

@SuppressWarnings("serial")
public class ExpressionException extends RuntimeException {
    private final int position;

    public ExpressionException(int position) {
        super();
        this.position = position;
    }

    public ExpressionException(int position, String message) {
        super(message);
        this.position = position;
    }

    public ExpressionException(int position, Throwable cause) {
        super(cause);
        this.position = position;
    }

    public ExpressionException(int position, String message, Throwable cause) {
        super(message, cause);
        this.position = position;
    }

    public int getPosition() {
        return position;
    }
}
