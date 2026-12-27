// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.mask;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.util.stream.Stream;

public class NegateMaskParser extends InputParser<Mask> {
    public NegateMaskParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override
    public Stream<String> getSuggestions(String input, ParserContext context) {
        if (input.isEmpty()) return Stream.of("!");
        if (!input.startsWith("!")) return Stream.empty();
        var matches = worldEdit.getMaskFactory().getSuggestions(input.substring(1), context);
        return matches.stream().map("!"::concat);
    }


    @Override
    public Mask parseFromInput(String input, ParserContext context) throws InputParseException {
        if (!input.startsWith("!")) return null;
        if (input.length() == 1) {
            throw new InputParseException(TranslatableComponent.of("worldedit.error.parser.negate-nothing"));
        }
        return Masks.negate(worldEdit.getMaskFactory().parseFromInput(input.substring(1), context));
    }
}
