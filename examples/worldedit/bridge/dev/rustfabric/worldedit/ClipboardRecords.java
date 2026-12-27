// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.entity.EntityTypes;
import java.io.IOException;
import java.nio.ByteBuffer;
import org.enginehub.linbus.tree.LinStringTag;

/** Hydrate detached snapshots only. A clipboard has no live world or runtime entity ids. */
final class ClipboardRecords {
    private ClipboardRecords() {}

    static void read(BlockArrayClipboard copy, byte[] payload, int offset) throws IOException {
        if (offset < 0 || offset > payload.length || payload.length - offset > (4 << 20)) {
            throw new IOException("Invalid clipboard entity bounds");
        }
        var input = ByteBuffer.wrap(payload, offset, payload.length - offset);
        int count = 0;
        while (input.hasRemaining()) {
            if (++count > 1024) throw new IOException("Too many clipboard entities");
            if (input.remaining() < 36) throw new IOException("Truncated clipboard entity header");
            var location = new Location(copy, input.getDouble(), input.getDouble(), input.getDouble(),
                    input.getFloat(), input.getFloat());
            int size = input.getInt();
            var root = TransferTags.readTag(input, size);
            if (!(root.value().get("id") instanceof LinStringTag id)) {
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
