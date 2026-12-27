// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import java.util.Set;
import java.util.function.Consumer;
import java.util.function.Function;

public interface ComponentBuilder<C extends BuildableComponent<C, B>, B extends ComponentBuilder<C, B>> {
    default B append(String text) { return append(TextComponent.of(text)); }
    default B append(String text, TextColor color) { return append(TextComponent.of(text, color)); }
    default B append(String text, TextColor color, TextDecoration... decorations) {
        return append(TextComponent.of(text, color, decorations));
    }
    default B append(String text, Consumer<? super TextComponent.Builder> edit) {
        return append(TextComponent.make(text, edit));
    }
    default B append(ComponentBuilder<?, ?> child) { return append(child.build()); }
    B append(Component child);
    B append(Component... children);
    B append(Iterable<? extends Component> children);

    @SuppressWarnings("unchecked")
    default B apply(Consumer<? super ComponentBuilder<?, ?>> edit) {
        edit.accept(this);
        return (B) this;
    }

    B applyDeep(Consumer<? super ComponentBuilder<?, ?>> edit);
    B mapChildren(Function<BuildableComponent<?, ?>, ? extends BuildableComponent<?, ?>> edit);
    B mapChildrenDeep(Function<BuildableComponent<?, ?>, ? extends BuildableComponent<?, ?>> edit);

    B style(Style value);
    B style(Consumer<Style.Builder> edit);
    B color(TextColor value);
    B colorIfAbsent(TextColor value);
    default B decorations(Set<TextDecoration> keys, boolean value) {
        return style(style -> keys.forEach(key -> style.decoration(key, value)));
    }
    default B decoration(TextDecoration key, boolean value) {
        return decoration(key, TextDecoration.State.byBoolean(value));
    }
    B decoration(TextDecoration key, TextDecoration.State value);
    B clickEvent(ClickEvent event);
    B hoverEvent(HoverEvent event);
    B insertion(String text);

    default B mergeStyle(Component other) { return mergeStyle(other, Style.Merge.all()); }
    default B mergeStyle(Component other, Style.Merge... fields) { return mergeStyle(other, Style.Merge.of(fields)); }
    B mergeStyle(Component other, Set<Style.Merge> fields);
    default B mergeColor(Component other) { return mergeStyle(other, Style.Merge.COLOR); }
    default B mergeDecorations(Component other) { return mergeStyle(other, Style.Merge.DECORATIONS); }
    default B mergeEvents(Component other) { return mergeStyle(other, Style.Merge.EVENTS); }
    B resetStyle();
    C build();
}
