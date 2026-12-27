// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import dev.rustfabric.worldedit.NativeNbt;
import java.io.Closeable;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;

@Deprecated
public final class NBTInputStream implements Closeable {
    final DataInputStream is;

    public NBTInputStream(InputStream stream) {
        is = new DataInputStream(stream);
    }

    public NamedTag readNamedTag() throws IOException {
        var root = NativeNbt.readRoot(is);
        return new NamedTag(root.name(), new CompoundTag(root.value()));
    }

    @Override
    public void close() throws IOException {
        is.close();
    }
}
