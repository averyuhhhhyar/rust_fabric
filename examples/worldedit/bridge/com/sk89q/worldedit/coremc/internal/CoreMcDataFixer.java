// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.google.gson.JsonParseException;
import com.mojang.datafixers.DSL.TypeReference;
import com.mojang.serialization.Dynamic;
import com.sk89q.worldedit.world.DataFixer;
import dev.rustfabric.worldedit.LegacyData;
import dev.rustfabric.worldedit.NativeNbt;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.NoSuchElementException;
import java.util.StringJoiner;
import java.util.UUID;
import java.util.concurrent.ThreadLocalRandom;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.NbtAccounter;
import net.minecraft.nbt.NbtIo;
import net.minecraft.nbt.NbtOps;
import net.minecraft.nbt.NbtUtils;
import net.minecraft.nbt.StringTag;
import net.minecraft.nbt.Tag;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.util.datafix.DataFixers;
import net.minecraft.util.datafix.fixes.References;
import net.minecraft.world.level.block.state.StateHolder;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Delegate version transitions to the running game, preserving the input's field names. */
public final class CoreMcDataFixer implements DataFixer {
    private static final int STATE_NAMES_CHANGED = 5006;
    private static final int FIRST_DFU_NBT = 1343;
    private static final int MAX_NBT_BYTES = 16 << 20;
    private final CoreMcPlatform platform;
    private final int target;

    // Keep this order synchronized with compat/datafix/Kind.
    public enum LegacyType {
        LEVEL(References.LEVEL),
        PLAYER(References.PLAYER),
        CHUNK(References.CHUNK),
        BLOCK_ENTITY(References.BLOCK_ENTITY),
        ENTITY(References.ENTITY),
        ITEM_INSTANCE(References.ITEM_STACK),
        OPTIONS(References.OPTIONS),
        STRUCTURE(References.STRUCTURE);

        private final TypeReference type;

        LegacyType(TypeReference type) { this.type = type; }
        public TypeReference getDFUType() { return type; }
    }

    public interface DataInspector {
        CompoundTag inspect(CompoundTag tag, int source, int target);
    }

    public interface DataConverter {
        int getDataVersion();
        CompoundTag convert(CompoundTag tag);
    }

    public CoreMcDataFixer(CoreMcPlatform platform, int dataVersion) {
        this.platform = platform;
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
        var input = NativeNbt.toMinecraft((LinCompoundTag) original);
        return (T) NativeNbt.fromMinecraft(convert(kind, input, source));
    }

    public CompoundTag convert(LegacyType type, CompoundTag tag) {
        return convert(type.getDFUType(), tag);
    }

    public CompoundTag convert(LegacyType type, CompoundTag tag, int source) {
        return convert(type.getDFUType(), tag, source);
    }

    public CompoundTag convert(LegacyType type, CompoundTag tag, int source, int destination) {
        return convert(type.getDFUType(), tag, source, destination);
    }

    public CompoundTag convert(TypeReference type, CompoundTag tag) {
        return convert(type, tag, tag.getIntOr("DataVersion", -1));
    }

    public CompoundTag convert(TypeReference type, CompoundTag tag, int source) {
        return convert(type, tag, source, target);
    }

    public CompoundTag convert(TypeReference type, CompoundTag tag, int source, int destination) {
        if (source >= destination) return tag;
        if (source < FIRST_DFU_NBT) {
            for (var legacy : LegacyType.values()) {
                if (!legacy.type.typeName().equals(type.typeName())) continue;
                int until = Math.min(destination, FIRST_DFU_NBT);
                tag = migrate(legacy, tag, source, until);
                source = until;
                break;
            }
        }
        if (source == destination) return tag;
        return (CompoundTag) DataFixers.getDataFixer().update(type,
            new Dynamic<>(NbtOps.INSTANCE, tag), source, destination).getValue();
    }

    private CompoundTag migrate(LegacyType kind, CompoundTag tag, int source, int until) {
        try {
            var bytes = new ByteArrayOutputStream() {
                @Override public void write(int b) {
                    if (count == MAX_NBT_BYTES) throw new IllegalArgumentException("Legacy NBT too large");
                    super.write(b);
                }

                @Override public void write(byte[] b, int off, int len) {
                    if (len > MAX_NBT_BYTES - count) throw new IllegalArgumentException("Legacy NBT too large");
                    super.write(b, off, len);
                }
            };
            NbtIo.write(tag, new DataOutputStream(bytes));
            byte[] output = (byte[]) LegacyData.convert(kind.ordinal(), source, until, platform, bytes.toByteArray());
            // A valid compound starts with 10. Other prefixes carry specific
            // legacy conversion errors without publishing a partial result.
            switch (output[0]) {
                case Tag.TAG_COMPOUND -> {
                    var input = new DataInputStream(new ByteArrayInputStream(output));
                    var fixed = NbtIo.read(input, NbtAccounter.create(8L * MAX_NBT_BYTES));
                    if (input.available() != 0) throw new IOException("Trailing legacy NBT");
                    return install(tag, fixed, kind == LegacyType.ENTITY && source < 135 && until >= 135);
                }
                case 0 -> throw new NoSuchElementException("No value present");
                case 1 -> Identifier.parse(new String(output, 1, output.length - 1, StandardCharsets.UTF_8));
                case 2 -> UUID.fromString(new String(output, 1, output.length - 1, StandardCharsets.UTF_8));
                case 3 -> throw new IndexOutOfBoundsException("Invalid legacy equipment or color");
                case 4 -> throw new ClassCastException("Expected legacy compound");
                default -> throw new IllegalArgumentException("Invalid or oversized legacy data");
            }
            throw new IllegalArgumentException("Invalid legacy identifier");
        } catch (IOException invalid) {
            throw new UncheckedIOException(invalid);
        }
    }

    // Direct convert callers retain the root. At data version 135 each
    // Riding link is reversed, so the original outer mount becomes the root.
    // Work from the rider toward the last mount to avoid transient cycles.
    private static CompoundTag install(CompoundTag original, CompoundTag fixed, boolean riding) {
        if (riding && original.getCompound("Riding").isPresent()) {
            var chain = new java.util.ArrayList<CompoundTag>();
            CompoundTag link = original;
            while (link != null) {
                chain.add(link);
                link = link.getCompound("Riding").orElse(null);
            }
            return installMount(chain, chain.size() - 1, fixed);
        }
        for (String key : List.copyOf(original.keySet())) original.remove(key);
        for (var entry : fixed.entrySet()) original.put(entry.getKey(), entry.getValue());
        return original;
    }

    private static CompoundTag installMount(List<CompoundTag> chain, int index, CompoundTag fixed) {
        if (index > 0) {
            var passengers = fixed.getList("Passengers").orElseThrow();
            passengers.set(0, installMount(chain, index - 1, passengers.getCompound(0).orElseThrow()));
        }
        return install(chain.get(index), fixed, false);
    }

    private static int profession() { return ThreadLocalRandom.current().nextInt(6); }

    // Registry-backed game codecs remain on the calling server thread.
    private static String component(Object owner, String raw) {
        var lookups = ((CoreMcPlatform) owner).serverRegistryAccess();
        String line = raw.equals("null") ? "" : raw;
        Component result = null;
        if (line.startsWith("\"") && line.endsWith("\"") || line.startsWith("{") && line.endsWith("}")) {
            try {
                result = ComponentConverter.Serializer.fromJson(line, lookups);
            } catch (JsonParseException invalid) {
                try {
                    result = ComponentConverter.Serializer.fromJsonLenient(line, lookups);
                } catch (JsonParseException malformed) {
                    // Preserve malformed JSON as literal text.
                }
            }
        }
        return ComponentConverter.Serializer.toJson(result == null ? Component.literal(line) : result, lookups);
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
