// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.io.Closeable;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import org.enginehub.linbus.stream.LinBinaryIO;
import org.enginehub.linbus.tree.LinRootEntry;

@Deprecated
public final class NBTInputStream implements Closeable {
    final DataInputStream is;

    public NBTInputStream(InputStream stream) {
        is = new DataInputStream(stream);
    }

    public NamedTag readNamedTag() throws IOException {
        var entry = LinBinaryIO.readUsing(is, LinRootEntry::readFrom);
        return new NamedTag(entry.name(), new CompoundTag(entry.value()));
    }

    @Override
    public void close() throws IOException {
        is.close();
    }
}
