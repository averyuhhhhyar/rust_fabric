// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.factory.parser.mask.BlocksMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.NegateMaskParser;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.internal.registry.AbstractFactory;
import java.util.List;

/** Complete a block list or its negation within the last space-separated condition. */
public final class MaskFactory extends AbstractFactory<Mask> {
    public MaskFactory(WorldEdit worldEdit) {
        super(worldEdit, new BlocksMaskParser(worldEdit));
        register(new NegateMaskParser(worldEdit));
    }

    @Override
    public List<String> getSuggestions(String input, ParserContext context) {
        String[] conditions = input.split(" ");
        if (conditions.length < 2) return super.getSuggestions(input, context);
        String previous = input.substring(0, input.lastIndexOf(' ') + 1);
        var matches = super.getSuggestions(conditions[conditions.length - 1], context);
        matches.replaceAll(previous::concat);
        return matches;
    }
}
