/*
 * This file is part of text, licensed under the MIT License.
 *
 * Copyright (c) 2017-2020 KyoriPowered
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to deal
 * in the Software without restriction, including without limitation the rights
 * to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 * copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in all
 * copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
 * SOFTWARE.
 */

package com.sk89q.worldedit.util.formatting.text.serializer.gson;

import com.google.gson.JsonDeserializationContext;
import com.google.gson.JsonDeserializer;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParseException;
import com.google.gson.JsonSerializationContext;
import com.google.gson.JsonSerializer;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import dev.rustfabric.worldedit.StyleFormat;
import java.lang.reflect.Type;

/** Preserve WorldEdit field names when delegating nested components to Gson. */
public class StyleSerializer implements JsonDeserializer<Style>, JsonSerializer<Style> {
    public static final StyleSerializer INSTANCE = new StyleSerializer();
    private static final TextDecoration[] DECORATIONS = TextDecoration.values();
    private static final String[] KEYS = {null, "value", "url", "command", "page"};
    private static final int[] FIELDS = new int[ClickEvent.Action.values().length];
    static final boolean PRE_1215;
    static final String CLICK_EVENT;
    static final String HOVER_EVENT;

    static {
        int dialect = StyleFormat.layout(dataVersion(), ClickEvent.Action.OPEN_URL.ordinal(),
            ClickEvent.Action.CHANGE_PAGE.ordinal(), ClickEvent.Action.RUN_COMMAND.ordinal(),
            ClickEvent.Action.SUGGEST_COMMAND.ordinal(), ClickEvent.Action.COPY_TO_CLIPBOARD.ordinal(), FIELDS);
        if (dialect < 0) throw new IllegalStateException("Invalid text click action layout");
        PRE_1215 = dialect == 0;
        CLICK_EVENT = PRE_1215 ? "clickEvent" : "click_event";
        HOVER_EVENT = PRE_1215 ? "hoverEvent" : "hover_event";
    }

    private static int dataVersion() {
        try {
            return WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.USER_COMMANDS)
                .getDataVersion();
        } catch (Exception unavailable) {
            // WorldEdit supports component parsing before platform registration.
            return Integer.MAX_VALUE;
        }
    }

    private static String field(ClickEvent.Action action) {
        String key = KEYS[FIELDS[action.ordinal()]];
        if (key == null) {
            throw new IllegalArgumentException("Can't convert action " + action + " to serialization key.");
        }
        return key;
    }

    private static void checkHover(HoverEvent.Action action, Object event) {
        if (!PRE_1215 && action != HoverEvent.Action.SHOW_TEXT) {
            throw new IllegalArgumentException("Don't know how to serialize " + event);
        }
    }

    @Override
    public Style deserialize(JsonElement element, Type type, JsonDeserializationContext context) {
        var json = element.getAsJsonObject();
        var style = Style.builder();
        if (json.get("color") instanceof com.google.gson.JsonPrimitive value) {
            // The API supports named colors only. Historically a decoration can also occupy this field.
            String name = value.getAsString();
            var color = TextColor.NAMES.value(name).orElse(null);
            if (color != null) style.color(color);
            else TextDecoration.NAMES.value(name).ifPresent(decoration -> style.decoration(decoration, true));
        }
        for (var decoration : DECORATIONS) {
            String name = TextDecoration.NAMES.name(decoration);
            if (json.has(name)) style.decoration(decoration, json.get(name).getAsBoolean());
        }
        if (json.has("insertion")) style.insertion(json.get("insertion").getAsString());

        var click = json.getAsJsonObject(CLICK_EVENT);
        if (click != null) {
            var raw = click.getAsJsonPrimitive("action");
            ClickEvent.Action action = raw == null ? null : ClickEvent.Action.NAMES.value(raw.getAsString())
                .orElseThrow(() -> new JsonParseException("invalid click action:  " + raw.getAsString()));
            if (action != null && action.readable()) {
                var value = click.getAsJsonPrimitive(field(action));
                if (value != null) style.clickEvent(ClickEvent.of(action, value.getAsString()));
            }
        }
        var hover = json.getAsJsonObject(HOVER_EVENT);
        if (hover != null) {
            var raw = hover.getAsJsonPrimitive("action");
            HoverEvent.Action action = raw == null ? null : HoverEvent.Action.NAMES.value(raw.getAsString())
                .orElseThrow(() -> new JsonParseException("invalid hover action:  " + raw.getAsString()));
            if (action != null && action.readable()) {
                checkHover(action, hover);
                var payload = hover.get("value");
                Component value = payload == null ? null : context.deserialize(payload, Component.class);
                if (value != null) style.hoverEvent(HoverEvent.of(action, value));
            }
        }
        return style.build();
    }

    @Override
    public JsonElement serialize(Style style, Type type, JsonSerializationContext context) {
        var json = new JsonObject();
        if (style.color() != null) json.addProperty("color", style.color().toString());
        for (var decoration : DECORATIONS) {
            var state = style.decoration(decoration);
            if (state != TextDecoration.State.NOT_SET) {
                json.addProperty(TextDecoration.NAMES.name(decoration), state == TextDecoration.State.TRUE);
            }
        }
        if (style.insertion() != null) json.add("insertion", context.serialize(style.insertion()));

        var click = style.clickEvent();
        if (click != null) {
            var event = new JsonObject();
            event.addProperty("action", click.action().toString());
            String key = field(click.action());
            if ("page".equals(key)) event.addProperty(key, Integer.valueOf(click.value()));
            else event.addProperty(key, click.value());
            json.add(CLICK_EVENT, event);
        }
        var hover = style.hoverEvent();
        if (hover != null) {
            checkHover(hover.action(), hover);
            var event = new JsonObject();
            event.addProperty("action", hover.action().toString());
            event.add("value", context.serialize(hover.value(), Component.class));
            json.add(HOVER_EVENT, event);
        }
        return json;
    }
}
