// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import java.util.Set;
import java.util.function.Consumer;
import java.util.function.Function;

/** Keep WorldEdit child and event identity until the immutable Adventure tree is materialized. */
abstract class ComponentBuilderAdapter<C extends BuildableComponent<C, B>, B extends ComponentBuilder<C, B>>
        implements ComponentBuilder<C, B> {
    private final List<Component> children = new ArrayList<>();
    private Style.Builder style = Style.builder();

    abstract B self();
    abstract C create(Style value, List<Component> children);

    @Override public C build() { return create(style.build(), List.copyOf(children)); }
    @Override public B append(Component child) {
        children.add(Objects.requireNonNull(child));
        return self();
    }

    @Override public B append(Component... values) { return append(Arrays.asList(values)); }
    @Override public B append(Iterable<? extends Component> values) {
        values.forEach(this::append);
        return self();
    }

    @Override public B applyDeep(Consumer<? super ComponentBuilder<?, ?>> edit) {
        apply(edit);
        return mapChildren(child -> child.toBuilder().applyDeep(edit).build());
    }

    @Override public B mapChildren(Function<BuildableComponent<?, ?>, ? extends BuildableComponent<?, ?>> edit) {
        children.replaceAll(child -> child instanceof BuildableComponent<?, ?> value
            ? Objects.requireNonNull(edit.apply(value)) : child);
        return self();
    }

    @Override public B mapChildrenDeep(Function<BuildableComponent<?, ?>, ? extends BuildableComponent<?, ?>> edit) {
        return mapChildren(child -> {
            var next = edit.apply(child);
            return next.children().isEmpty() ? next : next.toBuilder().mapChildrenDeep(edit).build();
        });
    }

    @Override public B style(Style value) {
        style = value.toBuilder();
        return self();
    }

    @Override public B style(Consumer<Style.Builder> edit) {
        edit.accept(style);
        return self();
    }

    @Override public B color(TextColor value) { return style(b -> b.color(value)); }
    @Override public B colorIfAbsent(TextColor value) { return style(b -> b.colorIfAbsent(value)); }
    @Override public B decoration(TextDecoration key, TextDecoration.State state) {
        return style(b -> b.decoration(key, state));
    }
    @Override public B clickEvent(ClickEvent event) { return style(b -> b.clickEvent(event)); }
    @Override public B hoverEvent(HoverEvent event) { return style(b -> b.hoverEvent(event)); }
    @Override public B insertion(String text) { return style(b -> b.insertion(text)); }
    @Override public B mergeStyle(Component other, Set<Style.Merge> fields) {
        return style(b -> b.merge(other.style(), fields));
    }
    @Override public B resetStyle() { return style(Style.empty()); }

    static final class Literal extends ComponentBuilderAdapter<TextComponent, TextComponent.Builder>
            implements TextComponent.Builder {
        private String content = "";

        @Override Literal self() { return this; }
        @Override public Literal content(String value) {
            content = Objects.requireNonNull(value);
            return this;
        }

        @Override TextComponent create(Style style, List<Component> children) {
            var text = style.isEmpty() ? TextComponent.of(content) : TextComponent.of(content, style);
            return children.isEmpty() ? text : text.children(children);
        }
    }

    static final class Translation extends ComponentBuilderAdapter<TranslatableComponent, TranslatableComponent.Builder>
            implements TranslatableComponent.Builder {
        private String key;
        private List<Component> args = List.of();

        @Override Translation self() { return this; }
        @Override public Translation key(String value) {
            key = Objects.requireNonNull(value);
            return this;
        }

        @Override public Translation args(ComponentBuilder<?, ?> value) { return args(value.build()); }
        @Override public Translation args(ComponentBuilder<?, ?>... values) {
            return args(Arrays.stream(values).map(ComponentBuilder::build).toList());
        }
        @Override public Translation args(Component value) { return args(List.of(value)); }
        @Override public Translation args(Component... values) { return args(List.of(values)); }
        @Override public Translation args(List<? extends Component> values) {
            args = List.copyOf(values);
            return this;
        }

        @Override TranslatableComponent create(Style style, List<Component> children) {
            if (key == null) throw new IllegalStateException("key must be set");
            var message = TranslatableComponent.of(key, args).style(style);
            return children.isEmpty() ? message : message.children(children);
        }
    }
}
