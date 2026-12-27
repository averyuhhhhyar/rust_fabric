// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonElement;
import com.google.gson.JsonParseException;
import com.google.gson.JsonParser;
import com.google.gson.Strictness;
import com.google.gson.stream.JsonReader;
import com.mojang.serialization.JsonOps;
import java.io.StringReader;
import net.minecraft.core.HolderLookup;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.ComponentSerialization;
import net.minecraft.network.chat.MutableComponent;

/** Use the active game's component codec and registry context in both directions. */
public final class ComponentConverter {
    public static class Serializer {
        private static final Gson JSON = new GsonBuilder().disableHtmlEscaping().create();

        private Serializer() {}

        static JsonElement serialize(Component value, HolderLookup.Provider lookups) {
            return ComponentSerialization.CODEC.encodeStart(lookups.createSerializationContext(JsonOps.INSTANCE), value)
                .getOrThrow(JsonParseException::new);
        }

        static MutableComponent deserialize(JsonElement value, HolderLookup.Provider lookups) {
            return (MutableComponent) ComponentSerialization.CODEC.parse(
                lookups.createSerializationContext(JsonOps.INSTANCE), value).getOrThrow(JsonParseException::new);
        }

        public static String toJson(Component value, HolderLookup.Provider lookups) {
            return JSON.toJson(serialize(value, lookups));
        }

        public static MutableComponent fromJson(JsonElement value, HolderLookup.Provider lookups) {
            return value == null ? null : deserialize(value, lookups);
        }

        public static MutableComponent fromJson(String json, HolderLookup.Provider lookups) {
            return fromJson(JsonParser.parseString(json), lookups);
        }

        public static MutableComponent fromJsonLenient(String json, HolderLookup.Provider lookups) {
            var reader = new JsonReader(new StringReader(json));
            reader.setStrictness(Strictness.LENIENT);
            return fromJson(JsonParser.parseReader(reader), lookups);
        }
    }
}
