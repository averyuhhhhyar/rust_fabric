// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.mask;

import com.sk89q.worldedit.EmptyClipboardException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.MatchMask;
import com.sk89q.worldedit.internal.registry.SimpleInputParser;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.util.List;

public class ClipboardMaskParser extends SimpleInputParser<Mask> {
    private static final List<String> ALIASES = List.of("#clipboard", "#copy");

    public ClipboardMaskParser(WorldEdit worldEdit) { super(worldEdit); }
    @Override public List<String> getMatchedAliases() { return ALIASES; }

    @Override
    public Mask parseFromSimpleInput(String input, ParserContext context) throws InputParseException {
        var extent = context.requireExtent();
        try {
            var clipboard = context.requireSession().getClipboard().getClipboard();
            return new MatchMask(extent, clipboard);
        } catch (EmptyClipboardException missing) {
            throw new InputParseException(TranslatableComponent.of("worldedit.error.empty-clipboard"));
        }
    }
}
