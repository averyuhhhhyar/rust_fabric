// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import java.util.List;
import java.util.Set;
import java.util.function.Consumer;

public interface TextComponent
        extends BuildableComponent<TextComponent, TextComponent.Builder>, ScopedComponent<TextComponent> {
    interface Builder extends ComponentBuilder<TextComponent, Builder> {
        Builder content(String content);
    }

    static Builder builder() { return new ComponentBuilderAdapter.Literal(); }
    static Builder builder(String content) { return builder().content(content); }
    static Builder builder(String content, TextColor color) { return builder(content).color(color); }

    static TextComponent make(Consumer<? super Builder> edit) { return make("", edit); }
    static TextComponent make(String content, Consumer<? super Builder> edit) {
        var builder = builder(content);
        edit.accept(builder);
        return builder.build();
    }

    static TextComponent join(Component separator, Component... values) { return join(separator, List.of(values)); }
    static TextComponent join(Component separator, Iterable<? extends Component> values) {
        var builder = builder();
        var iterator = values.iterator();
        if (iterator.hasNext()) builder.append(iterator.next());
        while (iterator.hasNext()) builder.append(separator).append(iterator.next());
        return builder.build();
    }

    static TextComponent of(String value, TextColor color, TextDecoration... decorations) {
        return of(value, Style.of(color, decorations));
    }
    static TextComponent of(String value, TextColor color, Set<TextDecoration> decorations) {
        return of(value, Style.of(color, decorations));
    }

    static TextComponent of(boolean value, Style style) { return of(String.valueOf(value), style); }
    static TextComponent of(boolean value, TextColor color) { return of(String.valueOf(value), color); }
    static TextComponent of(boolean value, TextColor color, TextDecoration... decorations) {
        return of(String.valueOf(value), color, decorations);
    }
    static TextComponent of(boolean value, TextColor color, Set<TextDecoration> decorations) {
        return of(String.valueOf(value), color, decorations);
    }
    static TextComponent of(char value, Style style) { return of(String.valueOf(value), style); }
    static TextComponent of(char value, TextColor color) { return of(String.valueOf(value), color); }
    static TextComponent of(char value, TextColor color, TextDecoration... decorations) {
        return of(String.valueOf(value), color, decorations);
    }
    static TextComponent of(char value, TextColor color, Set<TextDecoration> decorations) {
        return of(String.valueOf(value), color, decorations);
    }
    static TextComponent of(double value, Style style) { return of(String.valueOf(value), style); }
    static TextComponent of(double value, TextColor color) { return of(String.valueOf(value), color); }
    static TextComponent of(double value, TextColor color, TextDecoration... decorations) {
        return of(String.valueOf(value), color, decorations);
    }
    static TextComponent of(double value, TextColor color, Set<TextDecoration> decorations) {
        return of(String.valueOf(value), color, decorations);
    }
    static TextComponent of(float value, Style style) { return of(String.valueOf(value), style); }
    static TextComponent of(float value, TextColor color) { return of(String.valueOf(value), color); }
    static TextComponent of(float value, TextColor color, TextDecoration... decorations) {
        return of(String.valueOf(value), color, decorations);
    }
    static TextComponent of(float value, TextColor color, Set<TextDecoration> decorations) {
        return of(String.valueOf(value), color, decorations);
    }
    static TextComponent of(int value, Style style) { return of(String.valueOf(value), style); }
    static TextComponent of(int value, TextColor color) { return of(String.valueOf(value), color); }
    static TextComponent of(int value, TextColor color, TextDecoration... decorations) {
        return of(String.valueOf(value), color, decorations);
    }
    static TextComponent of(int value, TextColor color, Set<TextDecoration> decorations) {
        return of(String.valueOf(value), color, decorations);
    }
    static TextComponent of(long value, Style style) { return of(String.valueOf(value), style); }
    static TextComponent of(long value, TextColor color) { return of(String.valueOf(value), color); }
    static TextComponent of(long value, TextColor color, TextDecoration... decorations) {
        return of(String.valueOf(value), color, decorations);
    }
    static TextComponent of(long value, TextColor color, Set<TextDecoration> decorations) {
        return of(String.valueOf(value), color, decorations);
    }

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
