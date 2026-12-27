// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.factory.parser;

import com.google.common.base.CharMatcher;
import com.sk89q.util.StringUtil;
import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.NotABlockException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.blocks.MobSpawnerBlock;
import com.sk89q.worldedit.blocks.SignBlock;
import com.sk89q.worldedit.blocks.SkullBlock;
import com.sk89q.worldedit.command.util.SuggestionHelper;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.input.DisallowedUsageException;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.NoMatchException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.block.FuzzyBlockState;
import com.sk89q.worldedit.world.entity.EntityTypes;
import com.sk89q.worldedit.world.registry.LegacyMapper;
import dev.rustfabric.worldedit.LegacyLiteral;
import dev.rustfabric.worldedit.NativeNbt;
import java.io.IOException;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.stream.Stream;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Parsing and completion for named blocks, selected positions and player hands. */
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
        if (type == null) return Stream.empty();
        String properties = input.substring(bracket + 1);
        if (properties.isEmpty()) return type.getProperties().stream().map(property -> input + property.name() + "=");
        return SuggestionHelper.getBlockPropertySuggestions(key, type, properties);
    }


    private static final CharMatcher EXTRA = CharMatcher.anyOf("|;");

    @Override
    public BaseBlock parseFromInput(String input, ParserContext context) throws InputParseException {
        var parts = StringUtil.splitOutsideBrackets(input.trim(), EXTRA);
        int count = parts.size();
        while (count > 1 && parts.get(count - 1).isEmpty()) count--;
        if (count == 0) throw unknown(input);
        String text = parts.getFirst();
        if (context.isTryingLegacy()) {
            text = wool(text);
            BlockState legacy = numeric(text);
            if (legacy != null) return finish(legacy, null, input, context, parts, count);
        }

        // Rust returns UTF-16 ranges into this exact string. Reconstruct a diagnostic
        // only for a rejected shape, including the original unmodified trailing input.
        int[] spans = LegacyLiteral.spans(text);
        if (spans == null) spans = diagnosticRanges(text);
        String id = text.substring(0, spans[0]);
        BaseBlock source = switch (id.toLowerCase(Locale.ROOT)) {
            case "hand" -> held(context, HandSide.MAIN_HAND);
            case "offhand" -> held(context, HandSide.OFF_HAND);
            case "pos1" -> selected(context);
            default -> null;
        };
        if (source != null && source.getClass() != BaseBlock.class && !id.equalsIgnoreCase("pos1")) {
            return source;
        }
        BlockType type = source == null ? BlockTypes.get(id.toLowerCase(Locale.ROOT)) : source.getBlockType();
        if (type == null) throw unknown(input);
        var values = new HashMap<Property<?>, Object>();
        if (source != null) values.putAll(source.getStates());
        values.putAll(properties(text, spans, type, context));
        BlockState state = resolve(type, values, context.isPreferringWildcard());
        LinCompoundTag tag = source == null ? null : source.getNbt();
        if (spans[1] < spans[2]) {
            try {
                var supplied = NativeNbt.parse(text.substring(spans[1], spans[2]));
                tag = tag == null ? supplied : NativeNbt.merge(tag, supplied);
            } catch (IOException invalid) {
                throw new NoMatchException(error("invalid-nbt", input, invalid.getMessage()));
            }
        }
        return finish(state, tag, input, context, parts, count);
    }

    private BaseBlock finish(BlockState state, LinCompoundTag tag, String input,
                             ParserContext context, List<String> parts, int count) throws InputParseException {
        if (context.isRestricted() && !context.requireActor().hasPermission("worldedit.anyblock")
                && worldEdit.getConfiguration().disallowedBlocks.contains(state.getBlockType().id())) {
            throw new DisallowedUsageException(TranslatableComponent.of(
                "worldedit.error.disallowed-block", TextComponent.of(input)));
        }
        if (tag != null && count > 1) {
            throw new InputParseException(error("nbt-with-extra-data", parts.get(1)));
        }
        if (context.isTryingLegacy() && tag == null) return legacyPayload(state, parts, count);
        return state.toBaseBlock(tag);
    }

    @SuppressWarnings("deprecation")
    private BaseBlock legacyPayload(BlockState state, List<String> parts, int count) throws InputParseException {
        BlockType type = state.getBlockType();
        if (count > 1 && DeprecationUtil.isSign(type)) {
            String[] lines = {"", "", "", ""};
            for (int i = 1; i < count && i <= lines.length; i++) lines[i - 1] = parts.get(i);
            return new SignBlock(state, lines);
        }
        if (type == BlockTypes.SPAWNER) {
            if (count == 1) return new MobSpawnerBlock(state, EntityTypes.PIG.id());
            String name = parts.get(1);
            var entity = EntityTypes.get(name.toLowerCase(Locale.ROOT));
            if (entity == null) {
                throw new NoMatchException(TranslatableComponent.of(
                    "worldedit.error.unknown-entity", TextComponent.of(name)));
            }
            var platform = worldEdit.getPlatformManager().queryCapability(Capability.USER_COMMANDS);
            if (!platform.isValidMobType(entity.id())) {
                throw new NoMatchException(TranslatableComponent.of(
                    "worldedit.error.unknown-mob", TextComponent.of(entity.id())));
            }
            return new MobSpawnerBlock(state, entity.id());
        }
        if (type == BlockTypes.PLAYER_HEAD || type == BlockTypes.PLAYER_WALL_HEAD) {
            return count == 1 ? new SkullBlock(state) : new SkullBlock(state, parts.get(1).replace(' ', '_'));
        }
        return state.toBaseBlock();
    }

    private static BaseBlock held(ParserContext context, HandSide hand) throws InputParseException {
        if (!(context.requireActor() instanceof Player player)) {
            throw new InputParseException(error("player-only", hand == HandSide.MAIN_HAND ? "hand" : "offhand"));
        }
        try {
            return player.getBlockInHand(hand);
        } catch (NotABlockException invalid) {
            throw new InputParseException(invalid.getRichMessage());
        } catch (WorldEditException failure) {
            throw new InputParseException(TranslatableComponent.of(
                "worldedit.error.unknown", failure.getRichMessage()), failure);
        }
    }

    private static BaseBlock selected(ParserContext context) throws InputParseException {
        var world = context.requireWorld();
        try {
            var selector = context.requireSession().getRegionSelector(world);
            return world.getFullBlock(selector.getPrimaryPosition());
        } catch (IncompleteRegionException incomplete) {
            throw new InputParseException(TranslatableComponent.of("worldedit.error.incomplete-region"));
        }
    }

    private static String wool(String input) {
        String color = input.toLowerCase(Locale.ROOT).replace("grey", "gray");
        return switch (color) {
            case "lightblue" -> "minecraft:light_blue_wool";
            case "lightgray" -> "minecraft:light_gray_wool";
            case "white", "black", "blue", "brown", "cyan", "gray", "green", "light_blue", "light_gray",
                "lime", "magenta", "orange", "pink", "purple", "red", "yellow" -> "minecraft:" + color + "_wool";
            default -> input;
        };
    }

    private static BlockState numeric(String text) {
        int separator = text.indexOf(':');
        try {
            int id = Integer.parseInt(text, 0, separator < 0 ? text.length() : separator, 10);
            if (separator < 0) return LegacyMapper.getInstance().getBlockFromLegacy(id);
            int data = Integer.parseInt(text, separator + 1, text.length(), 10);
            return LegacyMapper.getInstance().getBlockFromLegacy(id, data);
        } catch (NumberFormatException named) {
            return null;
        }
    }

    private static Map<Property<?>, Object> properties(String input, int[] spans, BlockType type,
                                                       ParserContext context) throws InputParseException {
        var result = new HashMap<Property<?>, Object>();
        for (int i = 3; i < spans.length; i += 4) {
            if (spans[i] < 0) {
                String raw = input.substring(spans[0] + 1, spans[1] - 1).split(",")[(i - 3) / 4];
                throw new InputParseException(error("bad-state-format", raw));
            }
            String name = input.substring(spans[i], spans[i + 1]);
            String value = input.substring(spans[i + 2], spans[i + 3]);
            var property = type.getPropertyMap().get(name);
            if (property == null) {
                if (context.getActor() == null) return Map.of();
                throw new NoMatchException(error("unknown-property", name, type.id()));
            }
            if (result.containsKey(property)) {
                throw new InputParseException(error("duplicate-property", name));
            }
            try {
                result.put(property, property.getValueFor(value));
            } catch (IllegalArgumentException invalid) {
                throw new NoMatchException(error("unknown-value", value, property.name()));
            }
        }
        return result;
    }

    @SuppressWarnings("unchecked")
    private static BlockState resolve(BlockType type, Map<Property<?>, Object> values, boolean wildcard) {
        if (wildcard) {
            var builder = FuzzyBlockState.builder().type(type);
            values.forEach((property, value) -> builder.withProperty((Property<Object>) property, value));
            return builder.build();
        }
        var state = type.getDefaultState();
        for (var item : values.entrySet()) {
            state = state.with((Property<Object>) item.getKey(), item.getValue());
        }
        return state;
    }

    private static int after(String text, int start, String token) throws InputParseException {
        if (start + 1 == text.length()) {
            throw new InputParseException(error("hanging-l" + token, Integer.toString(start)));
        }
        int last = StringUtil.findMatchingCloseBracket(text, start);
        if (last < 0) throw new InputParseException(error("missing-r" + token));
        return last + 1;
    }

    private static int[] diagnosticRanges(String text) throws InputParseException {
        int nameEnd = 0;
        while (nameEnd < text.length() && "[{".indexOf(text.charAt(nameEnd)) < 0) nameEnd++;
        boolean state = text.startsWith("[", nameEnd);
        int tag = state ? after(text, nameEnd, "bracket") : nameEnd;
        int end = text.startsWith("{", tag) ? after(text, tag, "brace") : tag;
        if (end != text.length()) {
            String problem = switch (text.charAt(end)) {
                case '[' -> state ? "duplicate-state" : "state-after-nbt";
                case '{' -> "duplicate-nbt";
                default -> "trailing-input";
            };
            throw new NoMatchException(error(problem, text.substring(end)));
        }
        if (nameEnd == 0) throw new InputParseException(error("missing-type", text));
        // The native mapper has a bounded literal size. A valid block can still
        // carry a larger NBT payload, so preserve the unrestricted grammar here.
        var fields = state ? text.substring(nameEnd + 1, tag - 1).split(",") : new String[0];
        int[] ranges = new int[3 + 4 * fields.length];
        ranges[0] = nameEnd;
        ranges[1] = tag;
        ranges[2] = end;
        int offset = nameEnd + 1;
        int cursor = 3;
        for (String field : fields) {
            var pair = field.split("=");
            if (pair.length != 2) {
                ranges[cursor] = -1;
            } else {
                ranges[cursor] = offset;
                ranges[cursor + 1] = offset + pair[0].length();
                ranges[cursor + 2] = ranges[cursor + 1] + 1;
                ranges[cursor + 3] = ranges[cursor + 2] + pair[1].length();
            }
            cursor += 4;
            offset += field.length() + 1;
        }
        return ranges;
    }

    private static NoMatchException unknown(String input) {
        return new NoMatchException(TranslatableComponent.of("worldedit.error.unknown-block", TextComponent.of(input)));
    }

    private static Component error(String suffix, String... values) {
        Component[] args = new Component[values.length];
        for (int i = 0; i < values.length; i++) args[i] = TextComponent.of(values[i]);
        return TranslatableComponent.of("worldedit.error.parser." + suffix, args);
    }
}
