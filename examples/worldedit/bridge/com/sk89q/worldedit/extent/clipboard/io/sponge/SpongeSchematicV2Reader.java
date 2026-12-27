// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.sponge;

import com.sk89q.worldedit.extent.clipboard.Clipboard;
import com.sk89q.worldedit.extent.clipboard.io.ClipboardReader;
import dev.rustfabric.worldedit.SchematicData;
import dev.rustfabric.worldedit.SchematicInput;
import java.io.IOException;
import java.util.OptionalInt;
import org.enginehub.linbus.stream.LinStream;
import org.enginehub.linbus.tree.LinCompoundTag;

public class SpongeSchematicV2Reader implements ClipboardReader {
    private final LinStream input;

    public SpongeSchematicV2Reader(LinStream input) { this.input = input; }

    @Override public Clipboard read() throws IOException {
        return SchematicData.decode(SchematicInput.read(input, 2), 2);
    }

    public static Clipboard doRead(LinCompoundTag tag) throws IOException {
        return SchematicData.decode(tag, 2);
    }

    @Override public OptionalInt getDataVersion() { return SchematicInput.version(input, 2); }
    @Override public void close() throws IOException { SchematicInput.release(input); }
}
