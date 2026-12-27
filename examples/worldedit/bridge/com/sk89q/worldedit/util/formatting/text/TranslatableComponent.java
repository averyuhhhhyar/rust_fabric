// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import java.util.List;

public interface TranslatableComponent extends Component {
    static TranslatableComponent of(String key) {
        return new TranslatableComponentImpl(dev.rustfabric.worldedit.adventure.text.Component.translatable(key),
            Style.empty(), List.of(), List.of());
    }

    static TranslatableComponent of(String key, Component... args) {
        return of(key, List.of(args));
    }

    static TranslatableComponent of(String key, List<? extends Component> args) {
        return of(key).args(args);
    }

    static TranslatableComponent of(String key, TextColor color, List<? extends Component> args) {
        return (TranslatableComponent) of(key, args).color(color);
    }

    static TranslatableComponent of(String key, TextColor color, Component... args) {
        return (TranslatableComponent) of(key, args).color(color);
    }

    static TranslatableComponent of(String key, TextColor color) {
        return (TranslatableComponent) of(key).color(color);
    }

    String key();
    TranslatableComponent key(String key);
    List<Component> args();
    default TranslatableComponent args(Component... args) { return args(List.of(args)); }
    TranslatableComponent args(List<? extends Component> args);
}
