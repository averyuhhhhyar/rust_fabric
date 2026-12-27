// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io;

import com.google.common.collect.ImmutableSet;
import com.sk89q.worldedit.extent.clipboard.io.sponge.SpongeSchematicV1Reader;
import com.sk89q.worldedit.extent.clipboard.io.sponge.SpongeSchematicV2Reader;
import com.sk89q.worldedit.extent.clipboard.io.sponge.SpongeSchematicV2Writer;
import com.sk89q.worldedit.extent.clipboard.io.sponge.SpongeSchematicV3Reader;
import com.sk89q.worldedit.extent.clipboard.io.sponge.SpongeSchematicV3Writer;
import dev.rustfabric.worldedit.SchematicInput;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Set;
import java.util.zip.GZIPOutputStream;

public enum BuiltInClipboardFormat implements ClipboardFormat {
    MCEDIT_SCHEMATIC("mcedit", "mce", "schematic") {
        @Override public String getPrimaryFileExtension() { return "schematic"; }
        @Override public ClipboardReader getReader(InputStream input) throws IOException {
            return new MCEditSchematicReader(new SchematicInput(input));
        }
        @Override public ClipboardWriter getWriter(OutputStream output) throws IOException {
            throw readOnly();
        }
        @Override public boolean isFormat(InputStream input) { return SchematicInput.matches(input, 0); }
    },
    SPONGE_V1_SCHEMATIC("sponge.1") {
        @Override public String getPrimaryFileExtension() { return "schem"; }
        @Override public ClipboardReader getReader(InputStream input) throws IOException {
            return new SpongeSchematicV1Reader(new SchematicInput(input));
        }
        @Override public ClipboardWriter getWriter(OutputStream output) throws IOException {
            throw readOnly();
        }
        @Override public boolean isFormat(InputStream input) { return SchematicInput.matches(input, 1); }
    },
    SPONGE_V2_SCHEMATIC("sponge.2") {
        @Override public String getPrimaryFileExtension() { return "schem"; }
        @Override public ClipboardReader getReader(InputStream input) throws IOException {
            return new SpongeSchematicV2Reader(new SchematicInput(input));
        }
        @Override public ClipboardWriter getWriter(OutputStream output) throws IOException {
            return new SpongeSchematicV2Writer(new DataOutputStream(new GZIPOutputStream(output)));
        }
        @Override public boolean isFormat(InputStream input) { return SchematicInput.matches(input, 2); }
    },
    SPONGE_V3_SCHEMATIC("sponge.3", "sponge", "schem") {
        @Override public String getPrimaryFileExtension() { return "schem"; }
        @Override public ClipboardReader getReader(InputStream input) throws IOException {
            return new SpongeSchematicV3Reader(new SchematicInput(input));
        }
        @Override public ClipboardWriter getWriter(OutputStream output) throws IOException {
            return new SpongeSchematicV3Writer(new DataOutputStream(new GZIPOutputStream(output)));
        }
        @Override public boolean isFormat(InputStream input) { return SchematicInput.matches(input, 3); }
    };

    @Deprecated public static final BuiltInClipboardFormat SPONGE_SCHEMATIC = SPONGE_V2_SCHEMATIC;
    private final Set<String> aliases;

    BuiltInClipboardFormat(String... aliases) { this.aliases = ImmutableSet.copyOf(aliases); }

    private static IOException readOnly() { return new IOException("This format does not support saving"); }
    @Override public String getName() { return name(); }
    @Override public Set<String> getAliases() { return aliases; }
    @Override public Set<String> getFileExtensions() { return Set.of(getPrimaryFileExtension()); }
}
