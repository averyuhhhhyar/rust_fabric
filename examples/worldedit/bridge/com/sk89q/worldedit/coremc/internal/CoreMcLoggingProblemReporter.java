// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import java.util.function.Function;
import java.util.function.Supplier;
import net.minecraft.util.ProblemReporter;
import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;

/** Capture nested codec problems and format the context only on failure. */
public final class CoreMcLoggingProblemReporter implements ProblemReporter, AutoCloseable {
    private static final Logger LOGGER = LogManager.getLogger(CoreMcLoggingProblemReporter.class);
    private final Collector issues = new Collector();
    private final Supplier<String> context;

    CoreMcLoggingProblemReporter(Supplier<String> context) {
        this.context = context;
    }

    public static <T> T with(Supplier<String> context, Function<ProblemReporter, T> action) {
        try (var reporter = new CoreMcLoggingProblemReporter(context)) {
            return action.apply(reporter);
        }
    }

    @Override public ProblemReporter forChild(PathElement path) { return issues.forChild(path); }
    @Override public void report(Problem problem) { issues.report(problem); }

    @Override
    public void close() {
        if (issues.hasAnyProblems()) {
            LOGGER.warn("Problems were reported during {}: {}", context.get(), issues.getTreeReport());
        }
    }
}
