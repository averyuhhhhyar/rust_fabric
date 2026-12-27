// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.world.registry.LegacyMapper;

public class QueryTool implements BlockTool {
    @Override public boolean canUse(Actor actor) { return actor.hasPermission("worldedit.tool.info"); }

    private static TextComponent field(String text, TextColor color, String key) {
        var hover = TranslatableComponent.of("worldedit.tool.info." + key + ".hover");
        return TextComponent.of(text, color).hoverEvent(HoverEvent.of(HoverEvent.Action.SHOW_TEXT, hover));
    }

    @Override public boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        var world = BlockTool.requireWorld(clicked);
        var point = clicked.toVector().toBlockPoint();
        var block = world.getFullBlock(point);
        var result = TextComponent.builder();
        result.append(TextComponent.of("@" + point + ": ", TextColor.BLUE));
        result.append(block.getBlockType().getRichName().color(TextColor.YELLOW));
        String full = block.toString();
        result.append(field(" (" + full + ") ", TextColor.GRAY, "blockstate")
            .clickEvent(ClickEvent.of(ClickEvent.Action.COPY_TO_CLIPBOARD, full)));
        var state = block.toImmutableState();
        int id = BlockStateIdAccess.getBlockStateId(state);
        if (BlockStateIdAccess.isValidInternalId(id)) {
            result.append(field(" (" + id + ") ", TextColor.DARK_GRAY, "internalid"));
        }
        int[] legacy = LegacyMapper.getInstance().getLegacyFromBlock(state);
        if (legacy != null) {
            result.append(field(" (" + legacy[0] + ":" + legacy[1] + ") ", TextColor.DARK_GRAY, "legacy"));
        }
        int here = world.getBlockLightLevel(point);
        int above = world.getBlockLightLevel(point.add(0, 1, 0));
        result.append(field(" (" + here + "/" + above + ")", TextColor.WHITE, "light"));
        player.print(result.build());
        return true;
    }
}
