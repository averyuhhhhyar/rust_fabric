// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import java.util.List;

public interface TextComponent extends Component {
    static TextComponent of(String content) {
        return new TextComponentImpl(dev.rustfabric.worldedit.adventure.text.Component.text(content), Style.empty(), List.of());
    }

    static TextComponent of(String content, Style style) {
        return new TextComponentImpl(dev.rustfabric.worldedit.adventure.text.Component.text(content, style.asAdventure()), style, List.of());
    }

    static TextComponent of(String content, TextColor color) {
        return of(content, Style.empty().color(color));
    }

    static TextComponent of(int value) {
        return new TextComponentImpl(dev.rustfabric.worldedit.adventure.text.Component.text(value), Style.empty(), List.of());
    }

    String content();
    TextComponent content(String value);
}
