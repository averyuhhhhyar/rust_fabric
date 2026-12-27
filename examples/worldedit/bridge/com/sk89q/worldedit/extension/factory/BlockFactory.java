// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory;

import com.google.common.base.CharMatcher;
import com.sk89q.util.StringUtil;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.factory.parser.DefaultBlockParser;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.internal.registry.AbstractFactory;
import com.sk89q.worldedit.world.block.BaseBlock;
import java.util.HashSet;
import java.util.Set;

public class BlockFactory extends AbstractFactory<BaseBlock> {
    public BlockFactory(WorldEdit worldEdit) {
        super(worldEdit, new DefaultBlockParser(worldEdit));
    }


    public Set<BaseBlock> parseFromListInput(String input, ParserContext context) throws InputParseException {
        var blocks = new HashSet<BaseBlock>();
        for (String part : StringUtil.splitOutsideBrackets(input, CharMatcher.is(','))) {
            blocks.add(parseFromInput(part, context));
        }
        return blocks;
    }
}
