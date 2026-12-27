// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.LocalConfiguration;
import java.util.function.BiFunction;

/** Passive Java options. Reading these fields must never authorize an operation. */
public final class ConfigurationFields {
    private ConfigurationFields() {}

    public static void apply(LocalConfiguration config, BiFunction<String, String, String> text,
                             BiFunction<String, Integer, Integer> number, BiFunction<String, Boolean, Boolean> flag) {
        config.profile = flag.apply("profile", config.profile);
        config.traceUnflushedSessions = flag.apply("trace-unflushed-sessions", config.traceUnflushedSessions);
        config.shellSaveType = text.apply("shell-save-type", config.shellSaveType);
        config.logCommands = flag.apply("log-commands", config.logCommands);
        config.logFile = text.apply("log-file", config.logFile);
        config.logFormat = text.apply("log-format", config.logFormat);
        config.registerHelp = flag.apply("register-help", config.registerHelp);
        config.useInventory = flag.apply("use-inventory", config.useInventory);
        config.useInventoryOverride = flag.apply("use-inventory-override", config.useInventoryOverride);
        config.useInventoryCreativeOverride = flag.apply("use-inventory-creative-override", config.useInventoryCreativeOverride);
        config.scriptTimeout = number.apply("scripting-timeout", config.scriptTimeout);
        config.extendedYLimit = flag.apply("extended-y-limit", config.extendedYLimit);
        config.commandBlockSupport = flag.apply("command-block-support", config.commandBlockSupport);
    }
}
