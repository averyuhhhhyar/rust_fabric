// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.mask;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.RegionMask;
import com.sk89q.worldedit.internal.registry.SimpleInputParser;
import com.sk89q.worldedit.session.request.RequestSelection;
import java.util.List;

public class LazyRegionMaskParser extends SimpleInputParser<Mask> {
    private static final List<String> ALIASES = List.of("#dregion", "#dselection", "#dsel");

    public LazyRegionMaskParser(WorldEdit worldEdit) { super(worldEdit); }
    @Override public List<String> getMatchedAliases() { return ALIASES; }

    @Override
    public Mask parseFromSimpleInput(String input, ParserContext context) {
        return new RegionMask(new RequestSelection());
    }
}
