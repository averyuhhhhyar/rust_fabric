// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.blocks.BaseItem;
import com.sk89q.worldedit.command.util.SuggestionHelper;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.NoMatchException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.item.ItemTypes;
import com.sk89q.worldedit.world.registry.LegacyMapper;
import dev.rustfabric.worldedit.ItemArguments;
import dev.rustfabric.worldedit.NativeNbt;
import java.io.IOException;
import java.util.Locale;
import java.util.stream.Stream;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Resolve the parsed literal against this session's registry or the actor's hand. */
public class DefaultItemParser extends InputParser<BaseItem> {
    public DefaultItemParser(WorldEdit worldEdit) { super(worldEdit); }

    @Override
    public Stream<String> getSuggestions(String input, ParserContext context) {
        return SuggestionHelper.getNamespacedRegistrySuggestions(ItemType.REGISTRY, input);
    }

    @Override
    public BaseItem parseFromInput(String input, ParserContext context) throws InputParseException {
        int[] fields = new int[3];
        int kind = ItemArguments.layout(input.toCharArray(), context.isTryingLegacy(), fields);
        int end = fields[0];
        ItemType type;
        LinCompoundTag payload = null;
        switch (kind) {
            case -1 -> throw new InputParseException(TranslatableComponent.of(
                "worldedit.error.parser.hanging-lbrace", TextComponent.of(end)));
            case -2 -> throw new InputParseException(TranslatableComponent.of(
                "worldedit.error.parser.missing-rbrace"));
            case 1, 2 -> {
                if (!(context.requireActor() instanceof Player player)) {
                    throw new InputParseException(TranslatableComponent.of(
                        "worldedit.error.parser.player-only", TextComponent.of(kind == 1 ? "hand" : "offhand")));
                }
                var held = player.getItemInHand(kind == 1 ? HandSide.MAIN_HAND : HandSide.OFF_HAND);
                type = held.getType();
                payload = held.getNbt();
            }
            case 0, 3 -> {
                if (kind == 3) {
                    var legacy = LegacyMapper.getInstance().getItemFromLegacy(fields[1], fields[2]);
                    if (legacy != null) return new BaseItem(legacy);
                }
                type = ItemTypes.get(input.substring(0, end).toLowerCase(Locale.ROOT));
            }
            default -> throw new IllegalStateException("Invalid item layout");
        }
        if (type == null) {
            throw new NoMatchException(TranslatableComponent.of(
                "worldedit.error.unknown-item", TextComponent.of(input)));
        }
        if (end < input.length()) {
            try {
                var supplied = NativeNbt.parse(input.substring(end));
                payload = payload == null ? supplied : NativeNbt.merge(payload, supplied);
            } catch (IOException invalid) {
                throw new NoMatchException(TranslatableComponent.of("worldedit.error.invalid-nbt",
                    TextComponent.of(input), TextComponent.of(invalid.getMessage())));
            }
        }
        return new BaseItem(type, payload == null ? null : LazyReference.computed(payload));
    }
}
