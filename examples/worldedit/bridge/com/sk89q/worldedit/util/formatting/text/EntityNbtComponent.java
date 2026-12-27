// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import java.util.function.Consumer;

public interface EntityNbtComponent extends NbtComponent<EntityNbtComponent, EntityNbtComponent.Builder>,
        ScopedComponent<EntityNbtComponent> {
    static Builder builder() { return new DynamicComponents.EntityNbtBuilder(); }

    static EntityNbtComponent of(String nbtPath, String selector) {
        return builder().nbtPath(nbtPath).selector(selector).build();
    }

    static EntityNbtComponent make(Consumer<? super Builder> edit) {
        var builder = builder();
        edit.accept(builder);
        return builder.build();
    }

    String selector();
    EntityNbtComponent selector(String selector);

    interface Builder extends NbtComponentBuilder<EntityNbtComponent, Builder> {
        Builder selector(String selector);
    }
}
