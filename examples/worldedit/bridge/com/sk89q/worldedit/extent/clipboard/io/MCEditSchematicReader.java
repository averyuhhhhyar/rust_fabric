// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io;

import com.sk89q.jnbt.LinBusConverter;
import com.sk89q.jnbt.NBTInputStream;
import com.sk89q.worldedit.extent.clipboard.Clipboard;
import dev.rustfabric.worldedit.SchematicData;
import dev.rustfabric.worldedit.SchematicInput;
import java.io.IOException;
import org.enginehub.linbus.stream.LinStream;
import org.enginehub.linbus.tree.LinTagType;

public class MCEditSchematicReader implements ClipboardReader {
    private final LinStream input;

    @Deprecated
    public MCEditSchematicReader(NBTInputStream input) { this(LinBusConverter.convertStream(input)); }

    MCEditSchematicReader(LinStream input) { this.input = input; }

    @Override public Clipboard read() throws IOException {
        var root = input.readRoot();
        if (!"Schematic".equals(root.name())) throw new IOException("Tag 'Schematic' does not exist or is not first");
        var tag = root.value();
        if (!tag.value().containsKey("Blocks")) throw new IOException("Schematic file is missing a 'Blocks' tag");
        if (!"Alpha".equals(tag.getTag("Materials", LinTagType.stringTag()).value())) {
            throw new IOException("Schematic file is not an Alpha schematic");
        }
        return SchematicData.decode(tag, 0);
    }

    @Override public void close() throws IOException { SchematicInput.release(input); }
}
