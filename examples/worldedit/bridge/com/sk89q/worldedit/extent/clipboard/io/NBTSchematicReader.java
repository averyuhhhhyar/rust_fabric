// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io;

import com.sk89q.jnbt.Tag;
import java.io.IOException;
import java.util.Map;

@Deprecated
public abstract class NBTSchematicReader implements ClipboardReader {
    protected static <T extends Tag<?, ?>> T requireTag(Map<String, Tag<?, ?>> tags, String key, Class<T> type)
            throws IOException {
        if (!tags.containsKey(key)) {
            throw new IOException("Schematic file is missing a \"" + key + "\" tag of type " + type.getName());
        }
        var tag = tags.get(key);
        if (!type.isInstance(tag)) {
            throw new IOException(key + " tag is not of tag type " + type.getName() + ", got "
                    + tag.getClass().getName() + " instead");
        }
        return type.cast(tag);
    }

    protected static <T extends Tag<?, ?>> T getTag(Map<String, Tag<?, ?>> tags, String key, Class<T> type) {
        var tag = tags.get(key);
        return type.isInstance(tag) ? type.cast(tag) : null;
    }
}
