// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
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
            case dev.rustfabric.worldedit.adventure.text.KeybindComponent text ->
                new DynamicComponents.Keybind(text, style, children);
            case dev.rustfabric.worldedit.adventure.text.SelectorComponent text ->
                new DynamicComponents.Selector(text, style, children);
            case dev.rustfabric.worldedit.adventure.text.ScoreComponent text ->
                new DynamicComponents.Score(text, style, children);
            case dev.rustfabric.worldedit.adventure.text.BlockNBTComponent text ->
                new DynamicComponents.BlockNbt(text, style, children, Positions.convert(text.pos()));
            case dev.rustfabric.worldedit.adventure.text.EntityNBTComponent text ->
                new DynamicComponents.EntityNbt(text, style, children);
            case dev.rustfabric.worldedit.adventure.text.StorageNBTComponent text ->
                new DynamicComponents.StorageNbt(text, style, children, com.sk89q.worldedit.util.kyori.Key.of(text.storage().namespace(), text.storage().value()));
            default -> throw new IllegalArgumentException("Unsupported component " + value.getClass().getName());
        };
    }

    // Preserve WorldEdit's original event payloads even if Adventure normalizes
    // a page number or declines a malformed URL when constructing its own tree.
    List<Component> children();
    Component children(List<Component> children);

    Component append(Component child);
    default Component append(ComponentBuilder<?, ?> child) { return append(child.build()); }

    default boolean contains(Component target) {
        if (this == target) return true;
        for (var child : children()) if (child.contains(target)) return true;
        if (hoverEvent() != null) return hoverEvent().value().contains(target);
        return false;
    }

    default void detectCycle(Component child) {
        if (child.contains(this)) {
            throw new IllegalStateException("Component cycle detected between " + this + " and " + child);
        }
    }

    default Component style(Consumer<Style.Builder> edit, Style.Merge.Strategy strategy) {
        return style(style().edit(edit, strategy));
    }
    default Component mergeStyle(Component other) { return style(style().merge(other.style())); }
    default Component mergeStyle(Component other, Style.Merge... fields) {
        return mergeStyle(other, Style.Merge.of(fields));
    }
    default Component mergeStyle(Component other, Set<Style.Merge> fields) {
        return style(style().merge(other.style(), fields));
    }
    default Component mergeColor(Component other) { return mergeStyle(other, Style.Merge.COLOR); }
    default Component mergeDecorations(Component other) { return mergeStyle(other, Style.Merge.DECORATIONS); }
    default Component mergeEvents(Component other) { return mergeStyle(other, Style.Merge.EVENTS); }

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
