// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io;

import com.sk89q.worldedit.extent.clipboard.Clipboard;
import java.io.Closeable;
import java.io.IOException;
import java.util.OptionalInt;

public interface ClipboardReader extends Closeable {
    Clipboard read() throws IOException;

    default OptionalInt getDataVersion() { return OptionalInt.empty(); }
}
