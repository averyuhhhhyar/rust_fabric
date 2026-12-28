// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.function;

import java.io.IOException;
import java.io.UncheckedIOException;

@FunctionalInterface
public interface IORunnable {
    void run() throws IOException;

    static Runnable unchecked(IORunnable callback) {
        return () -> {
            try {
                callback.run();
            } catch (IOException cause) {
                throw new UncheckedIOException(cause);
            }
        };
    }
}
