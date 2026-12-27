// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.mask;

import com.google.common.base.CharMatcher;
import com.sk89q.util.StringUtil;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.internal.registry.InputParser;
import java.util.stream.Stream;

public class BlocksMaskParser extends InputParser<Mask> {
    private static final CharMatcher COMMA = CharMatcher.is(',');

    public BlocksMaskParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override
    public Stream<String> getSuggestions(String input, ParserContext context) {
        // StringUtil asks Rust for the ends of all bracketed spans in one call.
        String last = StringUtil.splitOutsideBrackets(input, COMMA).getLast();
        String previous = input.substring(0, input.length() - last.length());
        return worldEdit.getBlockFactory().getSuggestions(last, context).stream().map(previous::concat);
    }
}
