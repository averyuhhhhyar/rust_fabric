// SPDX-License-Identifier: GPL-3.0-or-later
package org.enginehub.linbus.format.snbt;

import dev.rustfabric.worldedit.NativeNbt;
import org.enginehub.linbus.stream.LinStream;
import org.enginehub.linbus.tree.LinRootEntry;

public final class LinStringIO {
    private LinStringIO() {}

    public static LinStream readFromString(String text) {
        return () -> new LinRootEntry("", NativeNbt.parse(text));
    }
}
