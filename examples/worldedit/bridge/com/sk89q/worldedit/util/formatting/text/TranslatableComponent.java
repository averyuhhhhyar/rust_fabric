// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import java.util.List;
import java.util.Set;
import java.util.function.Consumer;

public interface TranslatableComponent
        extends BuildableComponent<TranslatableComponent, TranslatableComponent.Builder>, ScopedComponent<TranslatableComponent> {
    interface Builder extends ComponentBuilder<TranslatableComponent, Builder> {
        Builder key(String key);
        Builder args(ComponentBuilder<?, ?> value);
        Builder args(ComponentBuilder<?, ?>... values);
        Builder args(Component value);
        Builder args(Component... values);
        Builder args(List<? extends Component> values);
    }

    static Builder builder() { return new ComponentBuilderAdapter.Translation(); }
    static Builder builder(String key) { return builder().key(key); }

    static TranslatableComponent make(Consumer<? super Builder> edit) {
        var builder = builder();
        edit.accept(builder);
        return builder.build();
    }
    static TranslatableComponent make(String key, Consumer<? super Builder> edit) {
        return make(key, List.of(), edit);
    }
    static TranslatableComponent make(String key, List<? extends Component> args, Consumer<? super Builder> edit) {
        var builder = builder(key).args(args);
        edit.accept(builder);
        return builder.build();
    }

    static TranslatableComponent of(String key, TextColor color, TextDecoration... decorations) {
        return of(key).style(Style.of(color, decorations));
    }
    static TranslatableComponent of(String key, TextColor color, Set<TextDecoration> decorations) {
        return of(key).style(Style.of(color, decorations));
    }
    static TranslatableComponent of(String key, TextColor color, Set<TextDecoration> decorations, Component... args) {
        return of(key, args).style(Style.of(color, decorations));
    }
    static TranslatableComponent of(String key, TextColor color, Set<TextDecoration> decorations,
            List<? extends Component> args) {
        return of(key, args).style(Style.of(color, decorations));
    }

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
        return of(key, args).color(color);
    }

    static TranslatableComponent of(String key, TextColor color, Component... args) {
        return of(key, args).color(color);
    }

    static TranslatableComponent of(String key, TextColor color) {
        return of(key).color(color);
    }

    String key();
    TranslatableComponent key(String key);
    List<Component> args();
    TranslatableComponent args(Component... args);
    TranslatableComponent args(List<? extends Component> args);
}
