// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.factory.parser.mask.AirMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.BiomeMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.BlockCategoryMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.BlockStateMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.BlocksMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.ClipboardMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.ExistingMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.ExposedMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.ExpressionMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.FullCubeMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.LazyRegionMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.NegateMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.NoiseMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.OffsetMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.RegionMaskParser;
import com.sk89q.worldedit.extension.factory.parser.mask.SolidMaskParser;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.NoMatchException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.MaskIntersection;
import com.sk89q.worldedit.internal.registry.AbstractFactory;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.util.ArrayList;
import java.util.List;

/** Parse a space-separated intersection and complete the active condition. */
public final class MaskFactory extends AbstractFactory<Mask> {
    public MaskFactory(WorldEdit worldEdit) {
        super(worldEdit, new BlocksMaskParser(worldEdit));
        register(new ClipboardMaskParser(worldEdit));
        register(new ExistingMaskParser(worldEdit));
        register(new AirMaskParser(worldEdit));
        register(new ExposedMaskParser(worldEdit));
        register(new SolidMaskParser(worldEdit));
        register(new FullCubeMaskParser(worldEdit));
        register(new LazyRegionMaskParser(worldEdit));
        register(new RegionMaskParser(worldEdit));
        register(new OffsetMaskParser(worldEdit));
        register(new NoiseMaskParser(worldEdit));
        register(new BlockStateMaskParser(worldEdit));
        register(new NegateMaskParser(worldEdit));
        register(new ExpressionMaskParser(worldEdit));
        register(new BlockCategoryMaskParser(worldEdit));
        register(new BiomeMaskParser(worldEdit));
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


    @Override
    public Mask parseFromInput(String input, ParserContext context) throws InputParseException {
        var conditions = new ArrayList<Mask>();
        for (String token : input.split(" ")) {
            if (!token.isEmpty()) conditions.add(super.parseFromInput(token, context));
        }
        return switch (conditions.size()) {
            case 0 -> throw new NoMatchException(TranslatableComponent.of(
                "worldedit.error.no-match", TextComponent.of(input)));
            case 1 -> conditions.getFirst();
            default -> new MaskIntersection(conditions);
        };
    }
}
