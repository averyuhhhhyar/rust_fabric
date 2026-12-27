// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import java.util.function.Consumer;

public interface ScoreComponent extends BuildableComponent<ScoreComponent, ScoreComponent.Builder>,
        ScopedComponent<ScoreComponent> {
    static Builder builder() { return new DynamicComponents.ScoreBuilder(); }
    static Builder builder(String name, String objective) { return builder().name(name).objective(objective); }

    static ScoreComponent of(String name, String objective) { return of(name, objective, null); }
    static ScoreComponent of(String name, String objective, String value) {
        return builder().name(name).objective(objective).value(value).build();
    }

    static ScoreComponent make(Consumer<? super Builder> edit) {
        var builder = builder();
        edit.accept(builder);
        return builder.build();
    }

    static ScoreComponent make(String name, String objective, Consumer<? super Builder> edit) {
        var builder = builder(name, objective);
        edit.accept(builder);
        return builder.build();
    }

    String name();
    ScoreComponent name(String name);
    String objective();
    ScoreComponent objective(String objective);
    String value();
    ScoreComponent value(String value);

    interface Builder extends ComponentBuilder<ScoreComponent, Builder> {
        Builder name(String name);
        Builder objective(String objective);
        Builder value(String value);
    }
}
