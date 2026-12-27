// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.jnbt.IntTag;
import com.sk89q.jnbt.NBTInputStream;
import com.sk89q.worldedit.extent.clipboard.Clipboard;
import com.sk89q.worldedit.extent.clipboard.io.sponge.ReaderUtil;
import com.sk89q.worldedit.extent.clipboard.io.sponge.SpongeSchematicV1Reader;
import com.sk89q.worldedit.extent.clipboard.io.sponge.SpongeSchematicV2Reader;
import com.sk89q.worldedit.internal.Constants;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.io.IOException;
import java.util.OptionalInt;

@Deprecated
public class SpongeSchematicReader extends NBTSchematicReader {
    private final NBTInputStream input;

    public SpongeSchematicReader(NBTInputStream input) { this.input = input; }

    private CompoundTag root() throws IOException { return (CompoundTag) input.readNamedTag().getTag(); }

    @Override public Clipboard read() throws IOException {
        var tag = root().toLinTag();
        int version = ReaderUtil.getSchematicVersion(tag);
        return switch (version) {
            case 1 -> SpongeSchematicV1Reader.doRead(tag);
            case 2 -> SpongeSchematicV2Reader.doRead(tag);
            default -> throw new SchematicLoadException(TranslatableComponent.of(
                    "worldedit.schematic.load.unsupported-version", TextComponent.of(version)));
        };
    }

    @Override public OptionalInt getDataVersion() {
        try {
            var tag = root();
            int version = ReaderUtil.getSchematicVersion(tag.toLinTag());
            if (version == 1) return OptionalInt.of(Constants.DATA_VERSION_MC_1_13_2);
            if (version == 2) {
                int value = requireTag(tag.getValue(), "DataVersion", IntTag.class).getValue();
                if (value >= 0) return OptionalInt.of(value);
            }
        } catch (IOException unavailable) {
            return OptionalInt.empty();
        }
        return OptionalInt.empty();
    }

    @Override public void close() throws IOException { input.close(); }
}
