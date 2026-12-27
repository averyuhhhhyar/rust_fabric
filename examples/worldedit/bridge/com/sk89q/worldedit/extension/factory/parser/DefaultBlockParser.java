// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.util.SuggestionHelper;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import java.util.Locale;
import java.util.stream.Stream;

/** Completion for named blocks, selected positions and player hands. */
public class DefaultBlockParser extends InputParser<BaseBlock> {
    public DefaultBlockParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override
    public Stream<String> getSuggestions(String input, ParserContext context) {
        int bracket = input.lastIndexOf('[');
        if (bracket < 0) {
            var actor = context.getActor();
            var aliases = actor != null && actor.isPlayer()
                ? Stream.of("pos1", "hand", "offhand") : Stream.of("pos1");
            String term = input.toLowerCase(Locale.ROOT);
            return Stream.concat(aliases.filter(alias -> alias.startsWith(term)),
                SuggestionHelper.getNamespacedRegistrySuggestions(BlockType.REGISTRY, input));
        }
        String key = input.substring(0, bracket).toLowerCase(Locale.ROOT);
        BlockType type = BlockTypes.get(key);
        if (type == null && context.getActor() instanceof Player player
                && (key.equals("hand") || key.equals("offhand"))) {
            HandSide hand = key.equals("hand") ? HandSide.MAIN_HAND : HandSide.OFF_HAND;
            var item = player.getItemInHand(hand).getType();
            if (item.hasBlockType()) type = item.getBlockType();
        }
        if (type == null && key.equals("pos1")) {
            var world = context.getWorld();
            var session = context.getSession();
            if (world != null && session != null) {
                try {
                    var point = session.getRegionSelector(world).getPrimaryPosition();
                    type = world.getBlock(point).getBlockType();
                } catch (IncompleteRegionException incomplete) {
                    return Stream.empty();
                }
            }
        }
        return SuggestionHelper.getBlockPropertySuggestions(key, type, input.substring(bracket + 1));
    }
}
