// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.pattern;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.util.SuggestionHelper;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.NoMatchException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.function.pattern.RandomPattern;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.block.BlockCategory;
import java.util.Locale;
import java.util.stream.Stream;

public class BlockCategoryPatternParser extends InputParser<Pattern> {
    public BlockCategoryPatternParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override public Stream<String> getSuggestions(String input, ParserContext context) {
        return SuggestionHelper.getBlockCategorySuggestions(input, true);
    }

    @Override public Pattern parseFromInput(String input, ParserContext context) throws InputParseException {
        if (!input.startsWith("##")) return null;
        boolean states = input.startsWith("##*");
        String name = input.substring(states ? 3 : 2).toLowerCase(Locale.ROOT);
        var category = BlockCategory.REGISTRY.get(name);
        if (category == null) {
            throw new NoMatchException(TranslatableComponent.of("worldedit.error.unknown-tag", TextComponent.of(name)));
        }
        var members = category.getAll();
        if (members.isEmpty()) {
            throw new InputParseException(TranslatableComponent.of(
                "worldedit.error.empty-tag", TextComponent.of(category.id())));
        }
        var choices = new RandomPattern();
        for (var block : members) {
            if (states) block.getAllStates().forEach(state -> choices.add(state, 1.0));
            else choices.add(block.getDefaultState(), 1.0);
        }
        return choices;
    }
}
