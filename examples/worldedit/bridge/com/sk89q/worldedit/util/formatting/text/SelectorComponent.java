// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import java.util.function.Consumer;

public interface SelectorComponent extends BuildableComponent<SelectorComponent, SelectorComponent.Builder>,
        ScopedComponent<SelectorComponent> {
    static Builder builder() { return new DynamicComponents.SelectorBuilder(); }
    static Builder builder(String pattern) { return builder().pattern(pattern); }

    static SelectorComponent of(String pattern) {
        return builder().pattern(pattern).build();
    }

    static SelectorComponent make(Consumer<? super Builder> edit) {
        var builder = builder();
        edit.accept(builder);
        return builder.build();
    }

    static SelectorComponent make(String pattern, Consumer<? super Builder> edit) {
        var builder = builder(pattern);
        edit.accept(builder);
        return builder.build();
    }

    String pattern();
    SelectorComponent pattern(String pattern);

    interface Builder extends ComponentBuilder<SelectorComponent, Builder> {
        Builder pattern(String pattern);
    }
}
