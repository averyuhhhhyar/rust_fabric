// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.util;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;

/** Obtain the calling class's logger from the host's Log4j API. */
public class LogManagerCompat {
    private LogManagerCompat() {}

    public static Logger getLogger() {
        String name = StackWalker.getInstance().walk(frames -> frames.skip(1)
            .findFirst().orElseThrow(() -> new AssertionError("No caller found")).getClassName());
        return LogManager.getLogger(name);
    }
}
