// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.mask;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.internal.registry.InputParser;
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
}
