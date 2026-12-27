// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.pattern;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.util.SuggestionHelper;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.extent.buffer.ExtentBuffer;
import com.sk89q.worldedit.function.pattern.ExtentBufferedCompositePattern;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.function.pattern.StateApplyingPattern;
import com.sk89q.worldedit.function.pattern.TypeApplyingPattern;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.PatternTokens;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.stream.Stream;

public class TypeOrStateApplyingPatternParser extends InputParser<Pattern> {
    public TypeOrStateApplyingPatternParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override public Stream<String> getSuggestions(String input, ParserContext context) {
        if (input.isEmpty()) return Stream.of("^");
        if (!input.startsWith("^")) return Stream.empty();
        String nested = input.substring(1);
        int bracket = nested.indexOf('[');
        if (bracket < 0 || nested.startsWith("#")) {
            return worldEdit.getPatternFactory().getSuggestions(nested, context).stream().map("^"::concat);
        }
        if (bracket == 0) return Stream.empty();
        String name = nested.substring(0, bracket);
        var type = BlockTypes.get(name.toLowerCase(Locale.ROOT));
        return SuggestionHelper.getBlockPropertySuggestions(name, type, nested.substring(bracket + 1)).map("^"::concat);
    }

    @Override public Pattern parseFromInput(String input, ParserContext context) throws InputParseException {
        if (!input.startsWith("^")) return null;
        var extent = context.requireExtent();
        String nested = input.substring(1);
        int bracket = nested.indexOf('[');
        if (bracket < 0 || nested.startsWith("#")) {
            return new TypeApplyingPattern(extent, worldEdit.getPatternFactory().parseFromInput(nested, context));
        }
        var requested = states(nested.substring(bracket + 1));
        if (bracket == 0) return new StateApplyingPattern(extent, requested);
        var buffer = new ExtentBuffer(extent);
        var type = worldEdit.getBlockFactory().parseFromInput(nested.substring(0, bracket), context).getBlockType();
        return new ExtentBufferedCompositePattern(buffer, new TypeApplyingPattern(buffer, type.getDefaultState()),
            new StateApplyingPattern(buffer, requested));
    }

    private static Map<String, String> states(String body) throws InputParseException {
        int[] span = new int[body.length()];
        int count = PatternTokens.states(body.toCharArray(), span);
        if (count == -6) {
            throw new InputParseException(TranslatableComponent.of("worldedit.error.parser.duplicate-property",
                TextComponent.of(body.substring(span[0], span[1]))));
        }
        if (count < 0) {
            String reason = switch (count) {
                case -1 -> "missing-rbracket";
                case -2 -> "empty-state";
                case -3 -> "missing-equals-separator";
                case -4 -> "empty-property";
                case -5 -> "empty-value";
                default -> throw new IllegalStateException("Invalid property layout");
            };
            throw new InputParseException(TranslatableComponent.of("worldedit.error.parser." + reason));
        }
        var result = new HashMap<String, String>();
        for (int i = 0; i < count; i += 3) {
            result.put(body.substring(span[i], span[i + 1]), body.substring(span[i + 1] + 1, span[i + 2]));
        }
        return result;
    }
}
