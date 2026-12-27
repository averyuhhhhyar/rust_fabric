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

/** Covariant compatibility API. Every update returns this component or calls children/style. */
@SuppressWarnings("unchecked")
public interface ScopedComponent<C extends Component> extends Component {
    @Override C children(List<Component> children);
    @Override C style(Style style);
    @Override default C style(Consumer<Style.Builder> edit) {
        return (C) Component.super.style(edit);
    }
    @Override default C style(Style.Builder builder) {
        return (C) Component.super.style(builder);
    }
    @Override default C mergeStyle(Component other) {
        return (C) Component.super.mergeStyle(other);
    }
    @Override default C mergeStyle(Component other, Style.Merge... fields) {
        return (C) Component.super.mergeStyle(other, fields);
    }
    @Override default C append(Component child) {
        var next = new ArrayList<>(children());
        next.add(child);
        return children(next);
    }
    @Override default C append(ComponentBuilder<?, ?> builder) {
        return (C) Component.super.append(builder);
    }
    @Override default C mergeStyle(Component other, Set<Style.Merge> fields) {
        return (C) Component.super.mergeStyle(other, fields);
    }
    @Override default C color(TextColor color) {
        return (C) Component.super.color(color);
    }
    @Override default C colorIfAbsent(TextColor color) {
        return (C) Component.super.colorIfAbsent(color);
    }
    @Override default C decoration(TextDecoration key, boolean value) {
        return (C) Component.super.decoration(key, value);
    }
    @Override default C decoration(TextDecoration key, TextDecoration.State value) {
        return (C) Component.super.decoration(key, value);
    }
    @Override default C clickEvent(ClickEvent event) {
        return (C) Component.super.clickEvent(event);
    }
    @Override default C hoverEvent(HoverEvent event) {
        return (C) Component.super.hoverEvent(event);
    }
    @Override default C insertion(String text) {
        return (C) Component.super.insertion(text);
    }
    @Override default C mergeColor(Component other) {
        return (C) Component.super.mergeColor(other);
    }
    @Override default C mergeDecorations(Component other) {
        return (C) Component.super.mergeDecorations(other);
    }
    @Override default C mergeEvents(Component other) {
        return (C) Component.super.mergeEvents(other);
    }
}
