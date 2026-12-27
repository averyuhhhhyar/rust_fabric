// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.sponge;

import com.sk89q.worldedit.extent.clipboard.Clipboard;
import com.sk89q.worldedit.extent.clipboard.io.ClipboardWriter;
import dev.rustfabric.worldedit.SchematicData;
import java.io.DataOutputStream;
import java.io.IOException;

public class SpongeSchematicV3Writer implements ClipboardWriter {
    private final DataOutputStream output;

    public SpongeSchematicV3Writer(DataOutputStream output) { this.output = output; }

    @Override public void write(Clipboard clipboard) throws IOException {
        SchematicData.write(output, clipboard, 3);
    }

    @Override public void close() throws IOException { output.close(); }
}
