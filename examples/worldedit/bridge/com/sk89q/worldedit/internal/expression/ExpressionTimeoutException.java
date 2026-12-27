// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.expression;

@SuppressWarnings("serial")
public class ExpressionTimeoutException extends EvaluationException {
    public ExpressionTimeoutException(String message) {
        super(-1, message);
    }
}
