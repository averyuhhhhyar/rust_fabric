// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.serializer.gson;

import com.google.gson.JsonDeserializationContext;
import com.google.gson.JsonDeserializer;
import com.google.gson.JsonElement;
import com.google.gson.JsonParseException;
import com.google.gson.JsonPrimitive;
import com.google.gson.JsonSerializationContext;
import com.google.gson.JsonSerializer;
import com.sk89q.worldedit.util.formatting.text.util.NameMap;
import java.lang.reflect.Type;

public class NameMapSerializer<E extends Enum<E>> implements JsonDeserializer<E>, JsonSerializer<E> {
    private final String label;
    private final NameMap<E> names;

    public NameMapSerializer(String label, NameMap<E> names) {
        this.label = label;
        this.names = names;
    }

    @Override public E deserialize(JsonElement json, Type type, JsonDeserializationContext context) {
        var name = json.getAsString();
        return names.value(name).orElseThrow(() -> new JsonParseException("invalid " + label + ":  " + name));
    }

    @Override public JsonElement serialize(E value, Type type, JsonSerializationContext context) {
        return new JsonPrimitive(names.name(value));
    }
}
