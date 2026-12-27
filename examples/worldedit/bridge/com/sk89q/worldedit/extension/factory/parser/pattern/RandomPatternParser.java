// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.pattern;

import com.google.common.base.CharMatcher;
import com.sk89q.util.StringUtil;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.function.pattern.RandomPattern;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import dev.rustfabric.worldedit.PatternTokens;
import java.util.stream.Stream;

public class RandomPatternParser extends InputParser<Pattern> {
    public RandomPatternParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override public Stream<String> getSuggestions(String input, ParserContext context) {
        var parts = StringUtil.splitOutsideBrackets(input, CharMatcher.is(','));
        String tail = parts.getLast();
        int[] span = new int[2];
        PatternTokens.weight(tail.toCharArray(), span);
        if (parts.size() == 1 && span[0] == 0) return Stream.empty();
        // Completion keeps the entire remainder after the first percent sign.
        String prefix = input.substring(0, input.length() - tail.length() + span[0]);
        return worldEdit.getPatternFactory().getSuggestions(tail.substring(span[0]), context)
            .stream().map(prefix::concat);
    }

    @Override public Pattern parseFromInput(String input, ParserContext context) throws InputParseException {
        var parts = StringUtil.splitOutsideBrackets(input, CharMatcher.is(','));
        if (parts.size() == 1) return null;
        var alternatives = new RandomPattern();
        int[] span = new int[2];
        for (String part : parts) {
            double weight = PatternTokens.weight(part.toCharArray(), span);
            if (span[0] != 0 && span[0] == span[1]) {
                throw new InputParseException(TranslatableComponent.of(
                    "worldedit.error.parser.missing-random-type", TextComponent.of(input)));
            }
            var nested = worldEdit.getPatternFactory().parseFromInput(part.substring(span[0], span[1]), context);
            alternatives.add(nested, weight);
        }
        return alternatives;
    }
}
