// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.jnbt;

import dev.rustfabric.worldedit.NativeNbt;
import java.io.Closeable;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.OutputStream;

@Deprecated
public final class NBTOutputStream implements Closeable {
    final DataOutputStream os;

    public NBTOutputStream(OutputStream stream) {
        os = new DataOutputStream(stream);
    }

    public void writeNamedTag(String name, Tag<?, ?> tag) throws IOException {
        var root = NativeNbt.toMinecraft(((CompoundTag) tag).toLinTag());
        os.writeByte(root.getId());
        os.writeUTF(name);
        root.write(os);
    }

    @Override
    public void close() throws IOException {
        os.close();
    }
}
