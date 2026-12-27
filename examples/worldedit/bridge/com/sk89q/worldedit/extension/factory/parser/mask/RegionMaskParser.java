// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.mask;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.RegionMask;
import com.sk89q.worldedit.internal.registry.SimpleInputParser;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.util.List;

public class RegionMaskParser extends SimpleInputParser<Mask> {
    public RegionMaskParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override public List<String> getMatchedAliases() { return List.of("#region", "#selection", "#sel"); }

    @Override
    public Mask parseFromSimpleInput(String input, ParserContext context) throws InputParseException {
        try {
            var selection = context.requireSession().getSelection(context.requireWorld());
            return new RegionMask(selection.clone());
        } catch (IncompleteRegionException incomplete) {
            throw new InputParseException(TranslatableComponent.of("worldedit.error.incomplete-region"));
        }
    }
}
