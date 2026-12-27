// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.generation;

import java.util.ArrayList;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.BooleanSupplier;
import java.util.function.Supplier;

/**
 * Bound submissions to the game's own generation pools. Never pump the
 * server queue or retain a level on an asynchronous continuation.
 */
final class TerrainBatch implements AutoCloseable {
    private static final AtomicBoolean BUSY = new AtomicBoolean();
    private static final int WIDTH = 4;
    private static final long POLL = TimeUnit.MILLISECONDS.toNanos(50);
    private final ArrayList<CompletableFuture<?>> tasks = new ArrayList<>(WIDTH);
    private final BooleanSupplier running;
    private final long end;
    private boolean closed;

    private TerrainBatch(BooleanSupplier running, long duration) {
        this.running = running;
        this.end = System.nanoTime() + duration;
    }

    static TerrainBatch acquire(BooleanSupplier running, long duration) {
        var batch = new TerrainBatch(running, duration);
        return BUSY.compareAndSet(false, true) ? batch : null;
    }

    void checkpoint() throws InterruptedException, TimeoutException {
        if (closed) throw new IllegalStateException("Generation batch closed");
        if (Thread.currentThread().isInterrupted()) throw new InterruptedException();
        if (!running.getAsBoolean() || end - System.nanoTime() <= 0) {
            throw new TimeoutException("World generation deadline or shutdown");
        }
    }

    void submit(Supplier<? extends CompletableFuture<?>> step)
            throws InterruptedException, ExecutionException, TimeoutException {
        checkpoint();
        tasks.add(step.get());
        if (tasks.size() == WIDTH) await();
    }

    void await() throws InterruptedException, ExecutionException, TimeoutException {
        for (var task : tasks) {
            for (;;) {
                checkpoint();
                try {
                    task.get(Math.min(POLL, end - System.nanoTime()), TimeUnit.NANOSECONDS);
                    break;
                } catch (TimeoutException elapsed) {
                    // A timed wait never cancels work that may still be
                    // writing to the detached volume. Check shutdown again.
                }
            }
        }
        tasks.clear();
        checkpoint();
    }

    @Override
    public void close() {
        if (closed) return;
        closed = true;
        // A failed submit, exception, timeout or shutdown may leave up
        // to WIDTH jobs. Release the single reservation only when every
        // accepted job really terminated. No world, path or batch is
        // captured by this completion.
        CompletableFuture.allOf(tasks.toArray(CompletableFuture<?>[]::new))
            .whenComplete((ignored, failure) -> BUSY.set(false));
    }
}
