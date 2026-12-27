// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.mask;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.ExistingBlockMask;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.OffsetsMask;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.math.BlockVector3;
import java.util.stream.Stream;

public class OffsetMaskParser extends InputParser<Mask> {
    public OffsetMaskParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override
    public Stream<String> getSuggestions(String input, ParserContext context) {
        if (input.isEmpty()) return Stream.of(">", "<", "~");
        char token = input.charAt(0);
        if ("><~".indexOf(token) < 0) return Stream.empty();
        return worldEdit.getMaskFactory().getSuggestions(input.substring(1), context).stream()
            .map(value -> token + value);
    }

    @Override
    public Mask parseFromInput(String input, ParserContext context) throws InputParseException {
        char token = input.charAt(0);
        if ("><~".indexOf(token) < 0) return null;
        Mask mask = input.length() == 1 ? new ExistingBlockMask(context.requireExtent())
            : worldEdit.getMaskFactory().parseFromInput(input.substring(1), context);
        if (token == '~') return OffsetsMask.adjacent(mask);
        return OffsetsMask.single(mask, BlockVector3.at(0, token == '>' ? -1 : 1, 0));
    }
}
