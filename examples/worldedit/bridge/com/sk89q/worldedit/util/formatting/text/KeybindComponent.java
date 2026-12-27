// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import java.util.Set;
import java.util.function.Consumer;

public interface KeybindComponent extends BuildableComponent<KeybindComponent, KeybindComponent.Builder>,
        ScopedComponent<KeybindComponent> {
    static Builder builder() { return new DynamicComponents.KeybindBuilder(); }
    static Builder builder(String keybind) { return builder().keybind(keybind); }

    static KeybindComponent of(String keybind) {
        return builder().keybind(keybind).build();
    }

    static KeybindComponent of(String key, TextColor color) { return builder(key).color(color).build(); }
    static KeybindComponent of(String key, TextColor color, TextDecoration... decorations) {
        return builder(key).style(Style.of(color, decorations)).build();
    }
    static KeybindComponent of(String key, TextColor color, Set<TextDecoration> decorations) {
        return builder(key).style(Style.of(color, decorations)).build();
    }

    static KeybindComponent make(Consumer<? super Builder> edit) {
        var builder = builder();
        edit.accept(builder);
        return builder.build();
    }

    static KeybindComponent make(String keybind, Consumer<? super Builder> edit) {
        var builder = builder(keybind);
        edit.accept(builder);
        return builder.build();
    }

    String keybind();
    KeybindComponent keybind(String keybind);

    interface Builder extends ComponentBuilder<KeybindComponent, Builder> {
        Builder keybind(String keybind);
    }
}
