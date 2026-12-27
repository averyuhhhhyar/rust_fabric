// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.sponge;

import java.io.IOException;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinTagType;

public class ReaderUtil {
    private ReaderUtil() {}

    public static int getSchematicVersion(LinCompoundTag tag) throws IOException {
        return tag.getTag("Version", LinTagType.intTag()).value();
    }
}
