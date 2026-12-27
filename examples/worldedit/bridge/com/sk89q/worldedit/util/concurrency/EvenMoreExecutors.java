// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.concurrency;

import com.google.common.util.concurrent.ThreadFactoryBuilder;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.LinkedBlockingDeque;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;

/** The platform creates workers only when the API caller submits work. */
public final class EvenMoreExecutors {
    private EvenMoreExecutors() {}

    public static ExecutorService newBoundedCachedThreadPool(int minThreads, int maxThreads, int queueSize) {
        return newBoundedCachedThreadPool(minThreads, maxThreads, queueSize, null);
    }

    public static ExecutorService newBoundedCachedThreadPool(
            int minThreads, int maxThreads, int queueSize, String threadFormat) {
        var result = new ThreadPoolExecutor(minThreads, maxThreads, 60L, TimeUnit.SECONDS,
            new LinkedBlockingDeque<>(queueSize));
        result.allowCoreThreadTimeOut(true);
        if (threadFormat != null) {
            result.setThreadFactory(new ThreadFactoryBuilder().setNameFormat(threadFormat).build());
        }
        return result;
    }
}
