// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.blocks.MobSpawnerBlock;
import com.sk89q.worldedit.blocks.SignBlock;
import com.sk89q.worldedit.blocks.SkullBlock;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.NoMatchException;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.entity.EntityTypes;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockTypes;
import java.io.IOException;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Resolves actorless block literals to canonical states. Invalid input returns null. */
public final class LegacyLiteral {
    private LegacyLiteral() {}

    /**
     * End of the type name and optional NBT range, then key/value ranges in UTF-16 units.
     * Callers supply the trimmed text used for slicing. A malformed assignment has four
     * negative indices. A negative NBT end requests a deferred tag diagnostic.
     * A structurally invalid literal has no spans.
     */
    public static int[] spans(String text) {
        if (text.length() > 65536) return null;
        int[] spans = new int[7 + 4 * (int) text.chars().filter(c -> c == ',').count()];
        int used = LegacyKeys.literal(text.toCharArray(), spans);
        if (used < 3) return null;
        return used == spans.length ? spans : Arrays.copyOf(spans, used);
    }

    /** Valid tags were checked in the same native call that found their bounds. */
    public static LinCompoundTag readTag(String text, int[] spans) throws IOException {
        int end = spans[2];
        String tag = text.substring(spans[1], Math.abs(end));
        return end < 0 ? NativeNbt.parse(tag) : NativeNbt.parseValidated(tag);
    }

    /** Both the command reader and DefaultBlockParser adapt these legacy wrappers. */
    @SuppressWarnings("deprecation")
    public static BaseBlock payload(WorldEdit worldEdit, BlockState state, List<String> parts, int count) throws InputParseException {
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

    // Legacy entries are literals. There is no actor, wildcard, or recursive legacy lookup.
    public static BlockState parse(String input) {
        String text = input.trim();
        int[] spans = spans(text);
        if (spans == null) return null;
        var type = BlockTypes.get(text.substring(0, spans[0]).toLowerCase(Locale.ROOT));
        if (type == null) return null;
        BlockState state = type.getDefaultState();
        Map<Property<?>, Object> values = new HashMap<>();
        for (int i = 3; i < spans.length; i += 4) {
            if (spans[i] < 0) return null;
            var property = type.getPropertyMap().get(text.substring(spans[i], spans[i + 1]));
            if (property == null) {
                // Without an actor, an unknown property discards the whole assignment list.
                values.clear();
                break;
            }
            if (values.containsKey(property)) return null;
            try {
                values.put(property, property.getValueFor(text.substring(spans[i + 2], spans[i + 3])));
            } catch (IllegalArgumentException invalid) {
                return null;
            }
        }
        for (var assignment : values.entrySet()) {
            @SuppressWarnings("unchecked")
            var key = (Property<Object>) assignment.getKey();
            state = state.with(key, assignment.getValue());
        }
        if (spans[1] != spans[2]) {
            try {
                // The mapper stores an immutable state, never the block entity payload.
                readTag(text, spans);
            } catch (IOException invalid) {
                return null;
            }
        }
        return state;
    }
}
