// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.mask;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.ExpressionMask;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.internal.expression.Expression;
import com.sk89q.worldedit.internal.expression.ExpressionException;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.math.transform.Identity;
import com.sk89q.worldedit.regions.shape.WorldEditExpressionEnvironment;
import com.sk89q.worldedit.session.SessionOwner;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.util.stream.Stream;

public class ExpressionMaskParser extends InputParser<Mask> {
    public ExpressionMaskParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override public Stream<String> getSuggestions(String input, ParserContext context) {
        return input.isEmpty() ? Stream.of("=") : Stream.empty();
    }

    @Override public Mask parseFromInput(String input, ParserContext context) throws InputParseException {
        if (!input.startsWith("=")) return null;
        try {
            var expression = Expression.compile(input.substring(1), "x", "y", "z");
            expression.setEnvironment(new WorldEditExpressionEnvironment(context.requireExtent(), new Identity()));
            SessionOwner owner = context.getActor();
            if (owner == null) return new ExpressionMask(expression);
            // Resolve the current session on each evaluation, even after session replacement.
            return new ExpressionMask(expression,
                () -> WorldEdit.getInstance().getSessionManager().get(owner).getTimeout());
        } catch (ExpressionException invalid) {
            throw new InputParseException(TranslatableComponent.of("worldedit.error.parser.invalid-expression"));
        }
    }
}
