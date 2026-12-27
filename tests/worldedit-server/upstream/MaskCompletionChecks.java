// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.factory.parser.mask.BlocksMaskParser;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.List;

/** Run once in a disposable class loader with fresh registries. */
public final class MaskCompletionChecks {
    private MaskCompletionChecks() {}

    public static void main(String[] args) {
        WorldEdit api = WorldEdit.getInstance();
        for (String key : List.of("minecraft:bricks", "minecraft:stone", "mod:bluestone")) {
            BlockType.REGISTRY.register(key, new BlockType(key));
        }
        var context = new ParserContext();
        context.setPreferringWildcard(true);
        context.setRestricted(false);
        context.setTryLegacy(false);
        var copy = new ParserContext(context);
        context.setRestricted(true);
        if (!copy.isPreferringWildcard() || copy.isRestricted() || copy.isTryingLegacy()) {
            throw new AssertionError("parser flags");
        }

        var parser = new BlocksMaskParser(api);
        for (String prefix : List.of("", ",", "stone ,", "chest{CustomName:'☂,snow'},", "button[powered=true],")) {
            var matches = parser.getSuggestions(prefix + "bri", copy).toList();
            if (!matches.equals(List.of(prefix + "bricks"))) throw new AssertionError(matches);
        }
        var factory = api.getMaskFactory();
        if (!factory.getSuggestions("stone !:blue", copy).contains("stone !mod:bluestone")) {
            throw new AssertionError("cross-namespace negation");
        }
        if (!factory.getSuggestions("!stone,bri", copy).contains("!stone,bricks")) {
            throw new AssertionError("negated list");
        }
        if (!api.getBlockFactory().getSuggestions("mod:", copy).equals(List.of("mod:bluestone"))) {
            throw new AssertionError("qualified key");
        }
    }
}
