// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io;

import com.sk89q.jnbt.LinBusConverter;
import com.sk89q.jnbt.NBTOutputStream;
import com.sk89q.worldedit.extent.clipboard.io.sponge.SpongeSchematicV2Writer;

@Deprecated
public class SpongeSchematicWriter extends SpongeSchematicV2Writer implements ClipboardWriter {
    public SpongeSchematicWriter(NBTOutputStream output) { super(LinBusConverter.convertStream(output)); }
}
