// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.mask;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.ExistingBlockMask;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.internal.registry.SimpleInputParser;
import java.util.List;

public class AirMaskParser extends SimpleInputParser<Mask> {
    private static final List<String> ALIASES = List.of("#air");

    public AirMaskParser(WorldEdit worldEdit) { super(worldEdit); }
    @Override public List<String> getMatchedAliases() { return ALIASES; }

    @Override
    public Mask parseFromSimpleInput(String input, ParserContext context) throws InputParseException {
        return Masks.negate(new ExistingBlockMask(context.requireExtent()));
    }
}
