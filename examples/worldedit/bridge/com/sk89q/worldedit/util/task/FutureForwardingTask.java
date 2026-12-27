// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.task;

import com.google.common.util.concurrent.ListenableFuture;
import com.sk89q.worldedit.util.task.progress.Progress;
import java.util.Objects;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/** Keep cancellation, timeouts and listener execution on the supplied JVM future. */
public class FutureForwardingTask<V> extends AbstractTask<V> {
    private final ListenableFuture<V> delegate;

    private FutureForwardingTask(ListenableFuture<V> future, String name, Object owner) {
        super(name, owner);
        delegate = Objects.requireNonNull(future);
    }

    public static <V> FutureForwardingTask<V> create(ListenableFuture<V> future, String name, Object owner) {
        return new FutureForwardingTask<>(future, name, owner);
    }

    @Override public void addListener(Runnable listener, Executor executor) {
        delegate.addListener(listener, executor);
    }
    @Override public boolean cancel(boolean interrupt) { return delegate.cancel(interrupt); }
    @Override public boolean isCancelled() { return delegate.isCancelled(); }
    @Override public boolean isDone() { return delegate.isDone(); }
    @Override public V get() throws InterruptedException, ExecutionException { return delegate.get(); }
    @Override public V get(long timeout, TimeUnit unit)
            throws InterruptedException, ExecutionException, TimeoutException {
        return delegate.get(timeout, unit);
    }

    @Override public Task.State getState() {
        if (isCancelled()) return Task.State.CANCELLED;
        if (!isDone()) return Task.State.RUNNING;
        try {
            get();
            return Task.State.SUCCEEDED;
        } catch (InterruptedException ignored) {
            return Task.State.CANCELLED;
        } catch (ExecutionException failed) {
            return Task.State.FAILED;
        }
    }

    @Override public Progress getProgress() { return Progress.indeterminate(); }
}
