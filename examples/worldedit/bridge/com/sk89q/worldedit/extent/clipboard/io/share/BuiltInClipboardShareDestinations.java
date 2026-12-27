// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.share;

import com.google.common.collect.ImmutableSet;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extent.clipboard.io.BuiltInClipboardFormat;
import com.sk89q.worldedit.extent.clipboard.io.ClipboardFormat;
import java.util.function.Consumer;

public enum BuiltInClipboardShareDestinations implements ClipboardShareDestination {
    ENGINEHUB_PASTEBIN("enginehub_paste", "ehpaste") {
        @Override public String getName() { return "EngineHub Paste"; }

        @Override public Consumer<Actor> share(ClipboardShareMetadata metadata, ShareOutputProvider serializer) {
            // Match the command's offline boundary, before giving the serializer access to world data.
            throw new UnsupportedOperationException("Schematic sharing is disabled.");
        }

        @Override public ClipboardFormat getDefaultFormat() {
            return BuiltInClipboardFormat.SPONGE_V2_SCHEMATIC;
        }

        @Override public boolean supportsFormat(ClipboardFormat format) { return format == getDefaultFormat(); }
    };

    private final ImmutableSet<String> aliases;

    BuiltInClipboardShareDestinations(String... aliases) { this.aliases = ImmutableSet.copyOf(aliases); }

    @Override public ImmutableSet<String> getAliases() { return aliases; }
    @Override public String getName() { return name(); }
}
