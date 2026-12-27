// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.function.Consumer;

/** WorldEdit's component descriptors over the mod's private Adventure types. */
public interface Component {
    dev.rustfabric.worldedit.adventure.text.Component asAdventure();

    static Component fromAdventure(dev.rustfabric.worldedit.adventure.text.Component value) {
        var style = Style.fromAdventure(value.style());
        var children = value.children().stream().map(Component::fromAdventure).toList();
        return switch (value) {
            case dev.rustfabric.worldedit.adventure.text.TextComponent text ->
                new TextComponentImpl(text, style, children);
            case dev.rustfabric.worldedit.adventure.text.TranslatableComponent text ->
                new TranslatableComponentImpl(text, style, children, text.arguments().stream().map(argument ->
                    argument.value() instanceof dev.rustfabric.worldedit.adventure.text.Component component
                        ? fromAdventure(component) : TextComponent.of(argument.value().toString())).toList());
            default -> throw new IllegalArgumentException("Unsupported component " + value.getClass().getName());
        };
    }

    // Preserve WorldEdit's original event payloads even if Adventure normalizes
    // a page number or declines a malformed URL when constructing its own tree.
    List<Component> children();
    Component children(List<Component> children);

    default Component append(Component child) {
        var next = new ArrayList<>(children());
        next.add(child);
        return children(next);
    }

    Style style();
    Component style(Style style);
    default Component style(Style.Builder builder) { return style(builder.build()); }
    default Component style(Consumer<Style.Builder> edit) { return style(style().edit(edit)); }
    default boolean hasStyling() { return !style().isEmpty(); }

    default ClickEvent clickEvent() { return style().clickEvent(); }
    default Component clickEvent(ClickEvent event) { return style(style().clickEvent(event)); }
    default HoverEvent hoverEvent() { return style().hoverEvent(); }
    default Component hoverEvent(HoverEvent event) { return style(style().hoverEvent(event)); }
    default String insertion() { return style().insertion(); }
    default Component insertion(String text) { return style(style().insertion(text)); }

    default boolean hasDecoration(TextDecoration key) { return style().hasDecoration(key); }
    default Set<TextDecoration> decorations() { return style().decorations(); }
    default Set<TextDecoration> decorations(Set<TextDecoration> output) { return style().decorations(output); }
    default TextDecoration.State decoration(TextDecoration key) { return style().decoration(key); }
    default Component decoration(TextDecoration key, boolean value) {
        return style(style().decoration(key, value));
    }
    default Component decoration(TextDecoration key, TextDecoration.State value) {
        return style(style().decoration(key, value));
    }

    default Component colorIfAbsent(TextColor color) { return color() == null ? color(color) : this; }
    default TextColor color() { return style().color(); }
    default Component color(TextColor color) { return style(style().color(color)); }
}
