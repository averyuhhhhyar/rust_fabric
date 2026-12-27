// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.serializer.plain;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.KeybindComponent;
import com.sk89q.worldedit.util.formatting.text.ScoreComponent;
import com.sk89q.worldedit.util.formatting.text.SelectorComponent;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.serializer.ComponentSerializer;
import java.util.function.Function;

/** Resolve legacy text callbacks on the caller's component instances, including nested children. */
public class PlainComponentSerializer implements ComponentSerializer<Component, TextComponent, String> {
    public static final PlainComponentSerializer INSTANCE = new PlainComponentSerializer();
    private final Function<KeybindComponent, String> keybind;
    private final Function<TranslatableComponent, String> translation;

    public PlainComponentSerializer() { this(key -> "", message -> ""); }

    public PlainComponentSerializer(Function<KeybindComponent, String> keybind,
                                    Function<TranslatableComponent, String> translation) {
        this.keybind = keybind;
        this.translation = translation;
    }

    @Override public TextComponent deserialize(String value) { return TextComponent.of(value); }
    @Override public String serialize(Component value) {
        var result = new StringBuilder();
        serialize(result, value);
        return result.toString();
    }

    public void serialize(StringBuilder result, Component value) {
        switch (value) {
            case TextComponent literal -> result.append(literal.content());
            case KeybindComponent key -> result.append(keybind.apply(key));
            case TranslatableComponent message -> result.append(translation.apply(message));
            case SelectorComponent selector -> result.append(selector.pattern());
            case ScoreComponent score -> result.append(score.value());
            default -> throw new IllegalArgumentException("Don't know how to turn " + value + " into a string");
        }
        for (var child : value.children()) serialize(result, child);
    }
}
