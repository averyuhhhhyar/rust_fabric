// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser.mask;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.util.SuggestionHelper;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.NoMatchException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.function.mask.BiomeMask;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.biome.BiomeType;
import java.util.Arrays;
import java.util.HashSet;
import java.util.stream.Stream;

public class BiomeMaskParser extends InputParser<Mask> {
    public BiomeMaskParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override
    public Stream<String> getSuggestions(String input, ParserContext context) {
        if (input.isEmpty()) return Stream.of("$");
        if (!input.startsWith("$")) return Stream.empty();
        String body = input.substring(1);
        int comma = body.lastIndexOf(',');
        if (comma <= 0) {
            return SuggestionHelper.getNamespacedRegistrySuggestions(BiomeType.REGISTRY, body).map("$"::concat);
        }
        String prefix = body.substring(0, comma + 1);
        var chosen = new HashSet<>(Arrays.asList(prefix.split(",")));
        return SuggestionHelper.getNamespacedRegistrySuggestions(BiomeType.REGISTRY, body.substring(comma + 1))
            .filter(value -> !chosen.contains(value)).map(value -> "$" + prefix + value);
    }

    @Override
    public Mask parseFromInput(String input, ParserContext context) throws InputParseException {
        if (!input.startsWith("$")) return null;
        var matches = new HashSet<BiomeType>();
        for (String key : input.substring(1).split(",", -1)) {
            var type = BiomeType.REGISTRY.get(key);
            if (type == null) {
                throw new NoMatchException(TranslatableComponent.of(
                    "worldedit.error.unknown-biome", TextComponent.of(key)));
            }
            matches.add(type);
        }
        return new BiomeMask(context.requireExtent(), matches);
    }
}
