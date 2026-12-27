// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.mojang.datafixers.DSL.TypeReference;
import com.mojang.serialization.Dynamic;
import com.sk89q.worldedit.world.DataFixer;
import dev.rustfabric.worldedit.NativeNbt;
import java.util.StringJoiner;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.NbtOps;
import net.minecraft.nbt.NbtUtils;
import net.minecraft.nbt.StringTag;
import net.minecraft.nbt.Tag;
import net.minecraft.util.datafix.DataFixers;
import net.minecraft.util.datafix.fixes.References;
import net.minecraft.world.level.block.state.StateHolder;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Delegate version transitions to the running game, preserving the input's field names. */
public final class CoreMcDataFixer implements DataFixer {
    private static final int STATE_NAMES_CHANGED = 5006;
    private static final int FIRST_DFU_NBT = 1343;
    private final int target;

    public CoreMcDataFixer(CoreMcPlatform platform, int dataVersion) {
        java.util.Objects.requireNonNull(platform);
        target = dataVersion;
    }

    @Override
    @SuppressWarnings("unchecked") // FixType has a private constructor and identity-typed constants.
    public <T> T fixUp(FixType<T> type, T original, int source) {
        if (type == FixTypes.BLOCK_STATE) return (T) state((String) original, source);
        if (type == FixTypes.ITEM_TYPE || type == FixTypes.BIOME) {
            var kind = type == FixTypes.ITEM_TYPE ? References.ITEM_NAME : References.BIOME;
            var name = (String) original;
            return (T) update(kind, StringTag.valueOf(name), source).asString().result().orElse(name);
        }
        TypeReference kind;
        if (type == FixTypes.CHUNK) kind = References.CHUNK;
        else if (type == FixTypes.BLOCK_ENTITY) kind = References.BLOCK_ENTITY;
        else if (type == FixTypes.ENTITY) kind = References.ENTITY;
        else return original;
        if (source >= target) return original;
        if (source < FIRST_DFU_NBT) {
            // Minecraft's fixer alone cannot migrate pre-1.13 chunk or entity payloads.
            throw new UnsupportedOperationException("NBT before data version " + FIRST_DFU_NBT);
        }
        var input = NativeNbt.toMinecraft((LinCompoundTag) original);
        return (T) NativeNbt.fromMinecraft((CompoundTag) update(kind, input, source).getValue());
    }

    private Dynamic<Tag> update(TypeReference kind, Tag input, int source) {
        return DataFixers.getDataFixer().update(kind, new Dynamic<>(NbtOps.INSTANCE, input), source, target);
    }

    private String state(String input, int source) {
        boolean legacy = source < STATE_NAMES_CHANGED;
        int open = input.indexOf('[');
        var data = new CompoundTag();
        data.putString(legacy ? NbtUtils.LEGACY_BLOCK_STATE_ID_TAG : StateHolder.ID_TAG,
            open < 0 ? input : input.substring(0, open));
        if (open >= 0) {
            var values = new CompoundTag();
            for (String entry : input.substring(open + 1, input.length() - 1).split(",")) {
                String[] pair = entry.split("=");
                values.putString(pair[0], pair[1]);
            }
            data.put(legacy ? NbtUtils.LEGACY_BLOCKSTATE_PROPERTY_TAG : StateHolder.PROPERTIES_TAG, values);
        }
        var updated = (CompoundTag) update(References.BLOCK_STATE, data, source).getValue();
        if (updated.isEmpty()) return "";
        String name = updated.getString(StateHolder.ID_TAG).orElseThrow();
        var properties = updated.getCompound(StateHolder.PROPERTIES_TAG).orElse(null);
        if (properties == null) return name;
        var result = new StringJoiner(",", name + "[", "]");
        for (String key : properties.keySet()) {
            result.add(key + "=" + properties.getString(key).orElseThrow().replace("\"", ""));
        }
        return result.toString();
    }
}
