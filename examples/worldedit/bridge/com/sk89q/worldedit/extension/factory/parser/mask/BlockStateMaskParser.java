// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.mask;

import com.google.common.base.Splitter;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.BlockStateMask;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.util.stream.Stream;

public class BlockStateMaskParser extends InputParser<Mask> {
    public BlockStateMaskParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override
    public Stream<String> getSuggestions(String input, ParserContext context) {
        return Stream.of("^[", "^=[").filter(value -> value.startsWith(input));
    }

    @Override
    public Mask parseFromInput(String input, ParserContext context) throws InputParseException {
        boolean strict = input.startsWith("^=[");
        if (!input.endsWith("]") || !(strict || input.startsWith("^["))) return null;
        String body = input.substring(strict ? 3 : 2, input.length() - 1);
        try {
            var extent = context.requireExtent();
            var entries = Splitter.on(',').omitEmptyStrings().trimResults().withKeyValueSeparator('=').split(body);
            return new BlockStateMask(extent, entries, strict);
        } catch (Exception failure) {
            throw new InputParseException(TranslatableComponent.of(
                "worldedit.error.parser.bad-state-format", TextComponent.of(body)), failure);
        }
    }
}
