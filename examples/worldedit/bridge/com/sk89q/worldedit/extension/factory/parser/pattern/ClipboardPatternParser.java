// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.pattern;

import com.sk89q.worldedit.EmptyClipboardException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.pattern.ClipboardPattern;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import dev.rustfabric.worldedit.PatternTokens;
import java.util.Locale;
import java.util.stream.Stream;

public class ClipboardPatternParser extends InputParser<Pattern> {
    public ClipboardPatternParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override public Stream<String> getSuggestions(String input, ParserContext context) {
        if (input.isEmpty()) return Stream.of("#clipboard");
        int at = input.indexOf('@');
        String term = (at < 0 ? input : input.substring(0, at)).toLowerCase(Locale.ROOT);
        String name = "#clipboard".startsWith(term) ? "#clipboard" : "#copy".startsWith(term) ? "#copy" : null;
        if (name == null) return Stream.empty();
        if (at < 0) return Stream.of(name, name + "@[x,y,z]");
        return at + 1 == input.length() ? Stream.of(input + "[x,y,z]") : Stream.empty();
    }

    @Override public Pattern parseFromInput(String input, ParserContext context) throws InputParseException {
        int[] xyz = new int[3];
        int kind = PatternTokens.offset(input.toCharArray(), xyz);
        if (kind == 0) return null;
        var session = context.requireSession();
        switch (kind) {
            case -1 -> throw new InputParseException(TranslatableComponent.of(
                "worldedit.error.parser.clipboard.missing-offset"));
            case -2 -> throw new InputParseException(TranslatableComponent.of(
                "worldedit.error.parser.clipboard.missing-coordinates"));
            case -3 -> throw new NumberFormatException(
                "For input string: \"" + input.substring(xyz[0], xyz[1]) + "\"");
            case 1 -> {
                try {
                    return new ClipboardPattern(session.getClipboard().getClipboard(), BlockVector3.at(xyz[0], xyz[1], xyz[2]));
                } catch (EmptyClipboardException empty) {
                    throw new InputParseException(TranslatableComponent.of("worldedit.error.empty-clipboard"));
                }
            }
            default -> throw new IllegalStateException("Invalid clipboard layout");
        }
    }
}
