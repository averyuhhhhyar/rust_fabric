// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later


package dev.rustfabric.worldedit;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.world.DataFixer;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;

/** A page of length-prefixed UTF-8 names or binary compounds. No level or entity construction. */
public final class SchematicUpgrade {
    private static final int LIMIT = 16 << 20;

    private SchematicUpgrade() {}

    private static final class Page extends ByteArrayOutputStream {
        @Override public void write(int b) {
            if (count == LIMIT) throw new IllegalArgumentException("Upgrade page too large");
            super.write(b);
        }

        @Override public void write(byte[] data, int start, int length) {
            if (length > LIMIT - count) throw new IllegalArgumentException("Upgrade page too large");
            super.write(data, start, length);
        }

        void finish(int start) {
            int length = count - start - 4;
            for (int i = 0; i < 4; i++) buf[start + i] = (byte) (length >>> (24 - i * 8));
        }
    }

    public static byte[] apply(int version, int kind, byte[] rows, Object supplied) throws IOException {
        // MCEditSchematicReader uses -1 for entities whose source predates versioned data.
        boolean legacyEntity = version == -1 && kind == 3;
        if (rows.length > LIMIT || rows.length == 0 || kind < 0 || kind > 3 || (version < 0 && !legacyEntity)) {
            throw new IllegalArgumentException("Invalid schematic upgrade");
        }
        DataFixer fixer = (DataFixer) supplied;
        if (fixer == null) {
            // Only live command upgrades resolve a fixer at the call site.
            var platform = WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.WORLD_EDITING);
            if (version >= platform.getDataVersion()) throw new IllegalArgumentException("Expected older data");
            fixer = platform.getDataFixer();
            if (fixer == null) throw new IOException("No data fixer available");
        }
        var source = new DataInputStream(new ByteArrayInputStream(rows));
        var page = new Page();
        var target = new DataOutputStream(page);
        for (int i = 0; source.available() > 0; i++) {
            int length = source.readInt();
            if (i >= 512 || length <= 0 || length > source.available()) {
                throw new IOException("Invalid upgrade record");
            }
            int start = page.size();
            target.writeInt(0);
            if (kind < 2) {
                var type = kind == 0 ? DataFixer.FixTypes.BLOCK_STATE : DataFixer.FixTypes.BIOME;
                var name = new String(source.readNBytes(length), StandardCharsets.UTF_8);
                target.write(fixer.fixUp(type, name, version).getBytes(StandardCharsets.UTF_8));
            } else {
                var type = kind == 2 ? DataFixer.FixTypes.BLOCK_ENTITY : DataFixer.FixTypes.ENTITY;
                int end = source.available() - length;
                var data = NativeNbt.readRoot(source).value();
                if (source.available() != end) throw new IOException("Incorrect compound length");
                NativeNbt.writeRoot(target, "", fixer.fixUp(type, data, version));
            }
            page.finish(start);
        }
        return page.toByteArray();
    }
}
