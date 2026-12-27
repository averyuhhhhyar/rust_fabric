// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.kyori.Key;
import java.util.function.Consumer;

public interface StorageNbtComponent extends NbtComponent<StorageNbtComponent, StorageNbtComponent.Builder>,
        ScopedComponent<StorageNbtComponent> {
    static Builder builder() { return new DynamicComponents.StorageNbtBuilder(); }

    static StorageNbtComponent of(String nbtPath, Key storage) {
        return builder().nbtPath(nbtPath).storage(storage).build();
    }

    static StorageNbtComponent make(Consumer<? super Builder> edit) {
        var builder = builder();
        edit.accept(builder);
        return builder.build();
    }

    Key storage();
    StorageNbtComponent storage(Key storage);

    interface Builder extends NbtComponentBuilder<StorageNbtComponent, Builder> {
        Builder storage(Key storage);
    }
}
