// SPDX-License-Identifier: GPL-3.0-or-later
package org.enginehub.linbus.tree;

import java.io.IOException;
import org.enginehub.linbus.stream.LinStream;

public record LinRootEntry(String name, LinCompoundTag value) implements ToLinTag<LinCompoundTag> {
    public static LinRootEntry readFrom(LinStream input) throws IOException {
        return input.readRoot();
    }

    @Override
    public LinCompoundTag toLinTag() {
        return LinCompoundTag.of(java.util.Map.of(name, value));
    }
}
