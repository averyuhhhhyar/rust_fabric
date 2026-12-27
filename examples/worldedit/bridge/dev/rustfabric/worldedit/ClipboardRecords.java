// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.entity.EntityTypes;
import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import org.enginehub.linbus.tree.LinStringTag;

/** Hydrate detached snapshots only. A clipboard has no live world or runtime entity ids. */
final class ClipboardRecords {
    private ClipboardRecords() {}

    static void read(BlockArrayClipboard copy, byte[] payload, int offset) throws IOException {
        var input = new DataInputStream(new ByteArrayInputStream(payload, offset, payload.length - offset));
        int count = 0;
        while (input.available() != 0) {
            if (++count > 1024) throw new IOException("Too many clipboard entities");
            var location = new Location(copy, input.readDouble(), input.readDouble(), input.readDouble(),
                    input.readFloat(), input.readFloat());
            int size = input.readInt();
            int remaining = input.available();
            if (size <= 0 || size > remaining) throw new IOException("Invalid clipboard entity length");
            var root = NativeNbt.readRoot(input).value();
            if (remaining - input.available() != size || !(root.value().get("id") instanceof LinStringTag id)) {
                throw new IOException("Malformed clipboard entity");
            }
            var type = EntityTypes.get(id.value());
            if (type == null || type.id().equals("minecraft:player")) {
                throw new IOException("Unsupported clipboard entity type");
            }
            copy.createEntity(location, new BaseEntity(type, LazyReference.computed(root)));
        }
    }
}
