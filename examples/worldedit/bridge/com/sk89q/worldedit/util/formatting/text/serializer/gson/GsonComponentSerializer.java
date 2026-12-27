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
import com.sk89q.worldedit.util.formatting.text.BlockNbtComponent;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.EntityNbtComponent;
import com.sk89q.worldedit.util.formatting.text.KeybindComponent;
import com.sk89q.worldedit.util.formatting.text.NbtComponent;
import com.sk89q.worldedit.util.formatting.text.ScoreComponent;
import com.sk89q.worldedit.util.formatting.text.SelectorComponent;
import com.sk89q.worldedit.util.formatting.text.StorageNbtComponent;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.serializer.ComponentSerializer;
import com.sk89q.worldedit.util.kyori.Key;
import java.lang.reflect.Type;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.regex.Pattern;

/** Bind WorldEdit's legacy component envelopes to the Gson supplied by Minecraft. */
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
        } else if (object.has("score")) {
            var score = object.getAsJsonObject("score");
            if (!score.has("name") || !score.has("objective")) {
                throw new JsonParseException("A score component requires a name and objective");
            }
            value = ScoreComponent.of(score.get("name").getAsString(), score.get("objective").getAsString(),
                score.has("value") ? score.get("value").getAsString() : null);
        } else if (object.has("selector")) {
            value = SelectorComponent.of(object.get("selector").getAsString());
        } else if (object.has("keybind")) {
            value = KeybindComponent.of(object.get("keybind").getAsString());
        } else if (object.has("nbt")) {
            String path = object.get("nbt").getAsString();
            boolean interpret = object.has("interpret") && object.get("interpret").getAsBoolean();
            if (object.has("block")) {
                value = BlockNbtComponent.of(path, position(object.get("block").getAsString())).interpret(interpret);
            } else if (object.has("entity")) {
                value = EntityNbtComponent.of(path, object.get("entity").getAsString()).interpret(interpret);
            } else if (object.has("storage")) {
                value = StorageNbtComponent.of(path, Key.of(object.get("storage").getAsString())).interpret(interpret);
            } else {
                throw unsupported(json);
            }
        } else {
            throw unsupported(json);
        }
        if (object.has("extra")) value = value.children(components(object.getAsJsonArray("extra"), context));
        Style style = context.deserialize(json, Style.class);
        return value.style(style);
    }

    private static JsonParseException unsupported(Object value) {
        return new JsonParseException("Don't know how to turn " + value + " into a Component");
    }

    // WorldEdit permits signed builder positions but the pinned wire syntax accepts unsigned axes only.
    private static final Pattern WORLD = Pattern.compile("~?[0-9]+");
    private static final Pattern LOCAL = Pattern.compile("[0-9]+(?:[.][0-9]+)?");

    private static BlockNbtComponent.Pos position(String source) {
        String[] axes = source.split(" ", 4);
        if (axes.length == 3) {
            boolean local = source.startsWith("^");
            for (var axis : axes) {
                if (local ? !axis.startsWith("^") || !LOCAL.matcher(axis.substring(1)).matches()
                        : !WORLD.matcher(axis).matches()) {
                    throw badPosition(source);
                }
            }
            if (local) {
                return BlockNbtComponent.LocalPos.of(Double.parseDouble(axes[0].substring(1)),
                    Double.parseDouble(axes[1].substring(1)), Double.parseDouble(axes[2].substring(1)));
            }
            return BlockNbtComponent.WorldPos.of(coordinate(axes[0]), coordinate(axes[1]), coordinate(axes[2]));
        }
        throw badPosition(source);
    }

    private static JsonParseException badPosition(String source) {
        return new JsonParseException("Don't know how to turn " + source + " into a Position");
    }

    private static BlockNbtComponent.WorldPos.Coordinate coordinate(String axis) {
        return axis.startsWith("~")
            ? BlockNbtComponent.WorldPos.Coordinate.relative(Integer.parseInt(axis.substring(1)))
            : BlockNbtComponent.WorldPos.Coordinate.absolute(Integer.parseInt(axis));
    }

    private static String position(BlockNbtComponent.Pos pos) {
        if (pos instanceof BlockNbtComponent.LocalPos local) {
            return "^" + local.left() + " ^" + local.up() + " ^" + local.forwards();
        }
        return pos.toString();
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
        } else if (value instanceof ScoreComponent score) {
            var details = new JsonObject();
            details.addProperty("name", score.name());
            details.addProperty("objective", score.objective());
            if (score.value() != null) details.addProperty("value", score.value());
            result.add("score", details);
        } else if (value instanceof SelectorComponent selector) {
            result.addProperty("selector", selector.pattern());
        } else if (value instanceof KeybindComponent key) {
            result.addProperty("keybind", key.keybind());
        } else if (value instanceof NbtComponent<?, ?> nbt) {
            result.addProperty("nbt", nbt.nbtPath());
            result.addProperty("interpret", nbt.interpret());
            switch (nbt) {
                case BlockNbtComponent block -> result.addProperty("block", position(block.pos()));
                case EntityNbtComponent entity -> result.addProperty("entity", entity.selector());
                case StorageNbtComponent storage -> result.addProperty("storage", storage.storage().asString());
                default -> throw unsupported(nbt);
            }
        } else {
            throw unsupported(value);
        }
        var children = value.children();
        if (!children.isEmpty()) result.add("extra", array(children, context));
        var style = context.serialize(value.style(), Style.class).getAsJsonObject();
        style.entrySet().forEach(entry -> result.add(entry.getKey(), entry.getValue()));
        return result;
    }
}
