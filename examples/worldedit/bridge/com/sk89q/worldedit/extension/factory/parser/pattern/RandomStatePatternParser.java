// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.pattern;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.function.pattern.RandomStatePattern;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.world.block.FuzzyBlockState;
import java.util.stream.Stream;

public class RandomStatePatternParser extends InputParser<Pattern> {
    public RandomStatePatternParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override public Stream<String> getSuggestions(String input, ParserContext context) {
        if (input.isEmpty()) return Stream.of("*");
        if (!input.startsWith("*")) return Stream.empty();
        return worldEdit.getBlockFactory().getSuggestions(input.substring(1), context).stream().map("*"::concat);
    }

    @Override public Pattern parseFromInput(String input, ParserContext context) throws InputParseException {
        if (!input.startsWith("*")) return null;
        boolean previous = context.isPreferringWildcard();
        context.setPreferringWildcard(true);
        // The reference restores this preference only after a successful nested parse.
        var block = worldEdit.getBlockFactory().parseFromInput(input.substring(1), context);
        context.setPreferringWildcard(previous);
        if (block.getStates().size() == block.getBlockType().getPropertyMap().size()) return block;
        return block.toImmutableState() instanceof FuzzyBlockState state ? new RandomStatePattern(state) : null;
    }
}
