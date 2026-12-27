// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.serializer.gson;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonDeserializationContext;
import com.google.gson.JsonDeserializer;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParseException;
import com.google.gson.JsonSerializationContext;
import com.google.gson.JsonSerializer;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.serializer.ComponentSerializer;
import java.lang.reflect.Type;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** Bind WorldEdit's text and translation envelopes to the Gson supplied by Minecraft. */
public class GsonComponentSerializer implements ComponentSerializer<Component, Component, String>,
        JsonDeserializer<Component>, JsonSerializer<Component> {
    public static final GsonComponentSerializer INSTANCE = new GsonComponentSerializer();
    private static final Gson GSON = populate(new GsonBuilder()).create();

    public static GsonBuilder populate(GsonBuilder builder) {
        return builder.registerTypeHierarchyAdapter(Component.class, INSTANCE)
            .registerTypeAdapter(Style.class, StyleSerializer.INSTANCE);
    }

    @Override
    public Component deserialize(String json) {
        return Objects.requireNonNull(GSON.fromJson(json, Component.class), "component");
    }

    @Override
    public String serialize(Component value) {
        return GSON.toJson(Objects.requireNonNull(value), Component.class);
    }

    private static List<Component> components(JsonArray array, JsonDeserializationContext context) {
        List<Component> result = new ArrayList<>(array.size());
        for (JsonElement element : array) result.add(context.deserialize(element, Component.class));
        return result;
    }

    @Override
    public Component deserialize(JsonElement json, Type type, JsonDeserializationContext context) {
        if (json.isJsonPrimitive()) return TextComponent.of(json.getAsString());
        if (json.isJsonArray()) {
            var sequence = components(json.getAsJsonArray(), context);
            if (sequence.isEmpty()) throw new JsonParseException("Empty component array");
            Component first = sequence.getFirst();
            for (int i = 1; i < sequence.size(); i++) first = first.append(sequence.get(i));
            return first;
        }
        JsonObject object = json.getAsJsonObject();
        Component value;
        if (object.has("text")) {
            value = TextComponent.of(object.get("text").getAsString());
        } else if (object.has("translate")) {
            value = TranslatableComponent.of(object.get("translate").getAsString(), object.has("with")
                ? components(object.getAsJsonArray("with"), context) : List.of());
        } else {
            throw new JsonParseException("Unsupported component " + json);
        }
        if (object.has("extra")) value = value.children(components(object.getAsJsonArray("extra"), context));
        Style style = context.deserialize(json, Style.class);
        return value.style(style);
    }

    private static JsonArray array(List<Component> components, JsonSerializationContext context) {
        var array = new JsonArray(components.size());
        for (var value : components) array.add(context.serialize(value, Component.class));
        return array;
    }

    @Override
    public JsonElement serialize(Component value, Type type, JsonSerializationContext context) {
        JsonObject result = new JsonObject();
        if (value instanceof TextComponent literal) {
            result.addProperty("text", literal.content());
        } else if (value instanceof TranslatableComponent translation) {
            result.addProperty("translate", translation.key());
            var arguments = translation.args();
            if (!arguments.isEmpty()) result.add("with", array(arguments, context));
        } else {
            throw new JsonParseException("Unsupported component " + value.getClass().getName());
        }
        var children = value.children();
        if (!children.isEmpty()) result.add("extra", array(children, context));
        var style = context.serialize(value.style(), Style.class).getAsJsonObject();
        style.entrySet().forEach(entry -> result.add(entry.getKey(), entry.getValue()));
        return result;
    }
}
