// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.block.BaseBlock;
import dev.rustfabric.worldedit.CycleChoice;
import dev.rustfabric.worldedit.SessionCycler;
import java.util.HashMap;
import java.util.List;
import java.util.UUID;

/** A primary click advances the value. A secondary click changes the selected property. */
public class BlockDataCyler implements DoubleActionBlockTool {
    private final HashMap<UUID, Property<?>> selected = new HashMap<>();

    private final Binding binding;

    public BlockDataCyler() { this(null); }
    private BlockDataCyler(Binding binding) { this.binding = binding; }

    /** Identity of a command-created tool. Holds no session or game references. */
    public static final class Binding {
        private final String identity;
        private final String item;
        private final long token;

        private Binding(String identity, String item, long token) {
            this.identity = identity;
            this.item = item;
            this.token = token;
        }

        public static Tool resolve(String identity, String item, Tool cached) {
            long current = SessionCycler.token(identity, item);
            if (current == 0) return cached;
            if (cached instanceof BlockDataCyler cycler && cycler.binding != null
                    && cycler.binding.token == current) return cached;
            return new BlockDataCyler(new Binding(identity, item, current));
        }

        private String exchange(String name) {
            return SessionCycler.exchange(identity, item, token, name);
        }
    }

    @Override public boolean canUse(Actor actor) {
        return actor.hasPermission("worldedit.tool.data-cycler");
    }

    @Override public boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        return cycle(config, player, session, clicked, false);
    }

    @Override public boolean actSecondary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        return cycle(config, player, session, clicked, true);
    }

    private boolean cycle(LocalConfiguration config, Player player, LocalSession session,
            Location clicked, boolean advance) {
        var point = clicked.toVector().toBlockPoint();
        var block = BlockTool.requireWorld(clicked).getFullBlock(point);
        if (!config.allowedDataCycleBlocks.isEmpty() && !player.hasPermission("worldedit.override.data-cycler")
                && !config.allowedDataCycleBlocks.contains(block.getBlockType().id())) {
            player.printError(TranslatableComponent.of("worldedit.tool.data-cycler.block-not-permitted"));
            return true;
        }
        var properties = List.copyOf(block.getStates().keySet());
        if (properties.isEmpty()) {
            player.printError(TranslatableComponent.of("worldedit.tool.data-cycler.cant-cycle"));
            return true;
        }
        var id = player.getUniqueId();
        var previous = selected.get(id);
        int prior = previous == null ? -2 : properties.indexOf(previous);
        boolean shared = binding != null && binding.identity.equals(id.toString());
        if (shared) {
            var name = binding.exchange("");
            if (!name.isEmpty()) {
                prior = -1;
                for (int i = 0; i < properties.size(); i++) {
                    if (properties.get(i).name().equals(name)) {
                        prior = i;
                        break;
                    }
                }
            }
        }
        var property = properties.get(CycleChoice.property(properties.size(), prior, advance));
        selected.put(id, property);
        if (shared) binding.exchange(property.name());
        if (advance) {
            player.printInfo(TranslatableComponent.of("worldedit.tool.data-cycler.cycling",
                TextComponent.of(property.name())));
        } else {
            change(player, session, clicked, block, property);
        }
        return true;
    }

    private static <V> void change(Player player, LocalSession session, Location clicked,
            BaseBlock block, Property<V> property) {
        var values = property.values();
        int index = values.indexOf(block.getState(property));
        V value = values.get((index + 1) % values.size());
        var updated = block.with(property, value);
        try (var edit = BlockTool.createEditSession(player, session, clicked)) {
            edit.disableBuffering();
            try {
                edit.setBlock(clicked.toVector().toBlockPoint(), updated);
                player.printInfo(TranslatableComponent.of("worldedit.tool.data-cycler.new-value",
                    TextComponent.of(property.name()), TextComponent.of(String.valueOf(value))));
            } catch (MaxChangedBlocksException limit) {
                player.printError(TranslatableComponent.of("worldedit.tool.max-block-changes"));
            } finally {
                session.remember(edit);
            }
        }
    }
}
