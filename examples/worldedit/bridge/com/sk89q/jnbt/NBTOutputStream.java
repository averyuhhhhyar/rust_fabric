// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import java.io.Closeable;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import org.enginehub.linbus.stream.LinBinaryIO;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinRootEntry;

@Deprecated
public final class NBTOutputStream implements Closeable {
    final DataOutputStream os;

    public NBTOutputStream(OutputStream stream) {
        os = new DataOutputStream(stream);
    }

    public void writeNamedTag(String name, Tag<?, ?> tag) throws IOException {
        var entry = new LinRootEntry(name, (LinCompoundTag) tag.toLinTag());
        LinBinaryIO.write(os, entry);
    }

    @Override
    public void close() throws IOException {
        os.close();
    }
}
