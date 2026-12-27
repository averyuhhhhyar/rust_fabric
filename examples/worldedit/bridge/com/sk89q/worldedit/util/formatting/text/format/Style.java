// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.format;

import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import dev.rustfabric.worldedit.adventure.text.format.NamedTextColor;
import java.util.EnumSet;
import java.util.Objects;
import java.util.Set;
import java.util.function.Consumer;

/**
 * WorldEdit's immutable style API over an Adventure style.
 * Preserve the original event values for WorldEdit's legacy JSON representation.
 */
public final class Style {
    private static final Style EMPTY = new Style(dev.rustfabric.worldedit.adventure.text.format.Style.empty(), null, null);
    private final dev.rustfabric.worldedit.adventure.text.format.Style delegate;
    private final ClickEvent click;
    private final HoverEvent hover;

    private Style(dev.rustfabric.worldedit.adventure.text.format.Style delegate, ClickEvent click, HoverEvent hover) {
        this.delegate = delegate;
        this.click = click;
        this.hover = hover;
    }

    public static Style fromAdventure(dev.rustfabric.worldedit.adventure.text.format.Style style) {
        return style.isEmpty() ? EMPTY : new Style(style,
            ClickEvent.fromAdventure(style.clickEvent()), HoverEvent.fromAdventure(style.hoverEvent()));
    }

    public dev.rustfabric.worldedit.adventure.text.format.Style asAdventure() { return delegate; }
    public static Style empty() { return EMPTY; }
    public static Builder builder() { return new Builder(EMPTY); }
    public Builder toBuilder() { return new Builder(this); }

    public static Style of(TextColor color) { return EMPTY.color(color); }
    public static Style of(TextDecoration decoration) { return EMPTY.decoration(decoration, true); }
    public static Style of(TextDecoration... decorations) { return of(null, decorations); }
    public static Style of(TextColor color, TextDecoration... decorations) {
        return of(color, TextDecoration.setOf(decorations));
    }
    public static Style of(TextColor color, Set<TextDecoration> decorations) {
        var result = builder().color(color);
        for (TextDecoration decoration : decorations) result.decoration(decoration, true);
        return result.build();
    }

    public static Style make(Consumer<Builder> operation) { return of(operation); }
    public static Style of(Consumer<Builder> operation) { return EMPTY.edit(operation); }
    public Style edit(Consumer<Builder> operation) {
        var result = toBuilder();
        operation.accept(result);
        return result.build();
    }

    public boolean isEmpty() { return delegate.isEmpty() && click == null && hover == null; }
    public TextColor color() {
        return delegate.color() instanceof NamedTextColor named ? TextColor.NAMES.value(named.name()).orElse(null) : null;
    }
    public boolean hasDecoration(TextDecoration decoration) { return delegate.hasDecoration(decoration.decoration); }
    public TextDecoration.State decoration(TextDecoration decoration) {
        return TextDecoration.State.valueOf(delegate.decoration(decoration.decoration).name());
    }
    public Set<TextDecoration> decorations() { return decorations(EnumSet.noneOf(TextDecoration.class)); }
    public Set<TextDecoration> decorations(Set<TextDecoration> result) {
        for (TextDecoration decoration : TextDecoration.values()) {
            if (hasDecoration(decoration)) result.add(decoration);
        }
        return result;
    }
    public ClickEvent clickEvent() { return click; }
    public HoverEvent hoverEvent() { return hover; }
    public String insertion() { return delegate.insertion(); }

    public Style color(TextColor color) {
        return new Style(delegate.color(color == null ? null : color.color), click, hover);
    }
    public Style colorIfAbsent(TextColor color) { return delegate.color() == null ? color(color) : this; }
    public Style decoration(TextDecoration decoration, boolean value) {
        return decoration(decoration, TextDecoration.State.byBoolean(value));
    }
    public Style decoration(TextDecoration decoration, TextDecoration.State value) {
        return new Style(delegate.decoration(decoration.decoration, value.state), click, hover);
    }
    public Style clickEvent(ClickEvent event) {
        return new Style(delegate.clickEvent(event == null ? null : event.asAdventure()), event, hover);
    }
    public Style hoverEvent(HoverEvent event) {
        return new Style(delegate.hoverEvent(event == null ? null : event.asAdventure()), click, event);
    }
    public Style insertion(String text) { return new Style(delegate.insertion(text), click, hover); }

    @Override public boolean equals(Object other) {
        return other instanceof Style style && delegate.equals(style.delegate)
            && Objects.equals(click, style.click) && Objects.equals(hover, style.hover);
    }
    @Override public int hashCode() { return Objects.hash(delegate, click, hover); }
    @Override public String toString() {
        return "Style{color=" + color() + ", obfuscated=" + decoration(TextDecoration.OBFUSCATED)
            + ", bold=" + decoration(TextDecoration.BOLD)
            + ", strikethrough=" + decoration(TextDecoration.STRIKETHROUGH)
            + ", underlined=" + decoration(TextDecoration.UNDERLINED) + ", italic=" + decoration(TextDecoration.ITALIC)
            + ", clickEvent=" + click + ", hoverEvent=" + hover + ", insertion=" + insertion() + "}";
    }

    public static class Builder {
        private final dev.rustfabric.worldedit.adventure.text.format.Style.Builder delegate;
        private ClickEvent click;
        private HoverEvent hover;

        private Builder(Style base) {
            delegate = base.delegate.toBuilder();
            click = base.click;
            hover = base.hover;
        }

        public Builder color(TextColor color) {
            delegate.color(color == null ? null : color.color);
            return this;
        }

        public Builder colorIfAbsent(TextColor color) {
            delegate.colorIfAbsent(color == null ? null : color.color);
            return this;
        }

        public Builder decoration(TextDecoration decoration, boolean value) {
            return decoration(decoration, TextDecoration.State.byBoolean(value));
        }

        public Builder decoration(TextDecoration decoration, TextDecoration.State value) {
            delegate.decoration(decoration.decoration, value.state);
            return this;
        }

        public Builder clickEvent(ClickEvent event) {
            delegate.clickEvent(event == null ? null : event.asAdventure());
            click = event;
            return this;
        }

        public Builder hoverEvent(HoverEvent event) {
            delegate.hoverEvent(event == null ? null : event.asAdventure());
            hover = event;
            return this;
        }

        public Builder insertion(String value) {
            delegate.insertion(value);
            return this;
        }

        public Style build() {
            var style = delegate.build();
            return style.isEmpty() && click == null && hover == null ? EMPTY : new Style(style, click, hover);
        }
    }
}
