// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import java.util.List;

public interface TextComponent extends Component {
    static TextComponent empty() { return TextComponentImpl.EMPTY; }
    static TextComponent space() { return TextComponentImpl.SPACE; }
    static TextComponent newline() { return TextComponentImpl.NEWLINE; }

    static TextComponent of(String content) {
        if (content.isEmpty()) return empty();
        return new TextComponentImpl(dev.rustfabric.worldedit.adventure.text.Component.text(content), Style.empty(), List.of());
    }

    static TextComponent of(String content, Style style) {
        return new TextComponentImpl(dev.rustfabric.worldedit.adventure.text.Component.text(content, style.asAdventure()), style, List.of());
    }

    static TextComponent of(String content, TextColor color) {
        return of(content, Style.empty().color(color));
    }

    static TextComponent of(boolean value) { return of(Boolean.toString(value)); }
    static TextComponent of(char value) { return of(Character.toString(value)); }
    static TextComponent of(long value) { return of(Long.toString(value)); }
    static TextComponent of(float value) { return of(Float.toString(value)); }
    static TextComponent of(double value) { return of(Double.toString(value)); }

    static TextComponent of(int value) {
        return new TextComponentImpl(dev.rustfabric.worldedit.adventure.text.Component.text(value), Style.empty(), List.of());
    }

    boolean isEmpty();
    String content();
    TextComponent content(String value);
}
