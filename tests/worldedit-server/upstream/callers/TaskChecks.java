// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.google.common.util.concurrent.Futures;
import com.google.common.util.concurrent.SettableFuture;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.util.task.AbstractTask;
import com.sk89q.worldedit.util.task.FutureForwardingTask;
import com.sk89q.worldedit.util.task.SimpleSupervisor;
import com.sk89q.worldedit.util.task.Supervisor;
import com.sk89q.worldedit.util.task.Task;
import com.sk89q.worldedit.util.task.TaskStateComparator;
import com.sk89q.worldedit.util.task.progress.Progress;
import com.sk89q.worldedit.util.task.progress.ProgressIterator;
import com.sk89q.worldedit.util.task.progress.ProgressObservable;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.NoSuchElementException;
import java.util.concurrent.CancellationException;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executor;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/** Use real futures and independently managed listeners, including synchronous completion. */
public final class TaskChecks {
    private static void record(String label, Object value) {
        System.out.println("RF_RESULT " + label + " " + value);
    }

    private static void progress() {
        var half = Progress.of(0.5);
        var zero = Progress.of(0);
        var nan = Progress.of(Double.NaN);
        // The pinned build leaves the divisor at zero in both overloads.
        record("split", List.of(Progress.split().getProgress(), Progress.split(zero).getProgress(),
            Progress.split(half, zero).getProgress(), Progress.split(List.of(half, nan)).getProgress(),
            Progress.splitObservables(() -> half, () -> zero).getProgress()));
        assert Progress.completed() == Progress.completed();
        assert Progress.indeterminate() == Progress.indeterminate();
        assert Progress.indeterminate().isIndeterminate() && !nan.isIndeterminate();
        assert Progress.of(1) != Progress.completed();
        record("values", List.of(Progress.of(Double.NEGATIVE_INFINITY).getProgress(),
            Progress.of(-0.0).getProgress(), Progress.of(4).getProgress(), nan.getProgress(),
            Progress.indeterminate().getProgress(), Progress.completed().getProgress()));
        var calls = new ArrayList<Integer>();
        ProgressObservable first = () -> { calls.add(1); return half; };
        ProgressObservable pending = () -> { calls.add(2); return Progress.indeterminate(); };
        ProgressObservable unreachable = () -> { throw new AssertionError(); };
        assert Progress.splitObservables(List.of(first, pending, unreachable)) == Progress.indeterminate();
        assert Progress.split(half, Progress.indeterminate(), null) == Progress.indeterminate();
        record("callbacks", calls);
    }

    private static void iterate() {
        var values = new ArrayList<>(List.of("first", "second"));
        var cursor = ProgressIterator.create(values);
        var steps = new ArrayList<Double>();
        steps.add(cursor.getProgress().getProgress());
        assert cursor.next().equals("first");
        cursor.remove();
        var saved = cursor.getProgress();
        assert saved != cursor.getProgress();
        assert cursor.hasNext() && cursor.next().equals("second") && !cursor.hasNext();
        try {
            throw new AssertionError(cursor.next());
        } catch (NoSuchElementException expected) {
            steps.add(saved.getProgress());
            steps.add(cursor.getProgress().getProgress());
        }
        record("iteration", List.of(values, steps));
        var sizes = new ArrayList<Double>();
        for (int size : List.of(-1, 0, 1, 3, 10)) {
            var p = ProgressIterator.create(List.of(1, 2).iterator(), size);
            sizes.add(p.getProgress().getProgress());
            p.forEachRemaining(item -> {});
            sizes.add(p.getProgress().getProgress());
        }
        record("sizes", sizes);
    }

    private static void futures() throws Exception {
        var supervisor = WorldEdit.getInstance().getSupervisor();
        assert supervisor == WorldEdit.getInstance().getSupervisor();
        assert supervisor.getTasks().isEmpty();
        var pending = SettableFuture.<String>create();
        var owner = new Object();
        var task = FutureForwardingTask.create(pending, "save", owner);
        var other = FutureForwardingTask.create(pending, "load", null);
        assert owner == task.getOwner() && other.getOwner() == null;
        assert task.getUniqueId() == task.getUniqueId() && !task.getUniqueId().equals(other.getUniqueId());
        var date = task.getCreationDate();
        date.setTime(42);
        assert task.getProgress() == Progress.indeterminate();
        record("metadata", List.of(task.getName(), task.getCreationDate().getTime(), other.getName()));
        supervisor.monitor(task);
        supervisor.monitor(other);
        supervisor.monitor(task);
        var snapshot = supervisor.getTasks();
        assert snapshot.equals(List.of(task, other, task));
        snapshot.clear();
        assert !task.isDone() && !task.isCancelled();
        var order = new ArrayList<String>();
        task.addListener(() -> order.add("before:" + supervisor.getTasks().size()), Runnable::run);
        try {
            throw new AssertionError(task.get(0, TimeUnit.MILLISECONDS));
        } catch (TimeoutException expected) {
            record("pending", List.of(task.getState(), supervisor.getTasks().size()));
        }
        assert pending.set("ok");
        other.addListener(() -> order.add("after:" + supervisor.getTasks().size()), Runnable::run);
        supervisor.monitor(other);
        assert supervisor.getTasks().isEmpty();
        assert task.isDone() && !task.isCancelled() && !task.cancel(true);
        record("success", List.of(task.get(), other.get(1, TimeUnit.SECONDS), task.getState(), order));

        var error = new IllegalArgumentException("failed");
        var failed = FutureForwardingTask.create(Futures.immediateFailedFuture(error), "failed", owner);
        supervisor.monitor(failed);
        try {
            throw new AssertionError(failed.get());
        } catch (ExecutionException wrapped) {
            assert wrapped.getCause() == error;
            record("failure", List.of(failed.getState(), supervisor.getTasks().size()));
        }
        var next = SettableFuture.<String>create();
        var cancelled = FutureForwardingTask.create(next, "cancel", owner);
        supervisor.monitor(cancelled);
        assert cancelled.cancel(false) && next.isCancelled();
        try {
            throw new AssertionError(cancelled.get());
        } catch (CancellationException expected) {
            record("cancelled", List.of(cancelled.getState(), supervisor.getTasks().size()));
        }
        Comparator<Task<?>> orderByState = new TaskStateComparator();
        var queued = new Probe();
        var running = FutureForwardingTask.create(SettableFuture.create(), "waiting", owner);
        var sorted = new ArrayList<Task<?>>(List.of(task, failed, cancelled, queued, running));
        sorted.sort(orderByState);
        assert orderByState.compare(task, other) == 0;
        record("states", sorted.stream().map(Task::getState).toList());
    }

    private static final class Probe extends AbstractTask<String> {
        Runnable onAttach = () -> {};
        Probe() { super("probe", null); }
        @Override public Task.State getState() { return isDone() ? Task.State.SUCCEEDED : Task.State.SCHEDULED; }
        @Override public Progress getProgress() { return Progress.indeterminate(); }
        @Override public void addListener(Runnable listener, Executor executor) {
            onAttach.run();
            super.addListener(listener, executor);
        }
        boolean complete() { return set("done"); }
    }

    private static void concurrent() throws Exception {
        Supervisor supervisor = new SimpleSupervisor();
        var task = new Probe();
        var trace = new ArrayList<Integer>();
        try (var worker = Executors.newSingleThreadExecutor()) {
            task.onAttach = () -> {
                try {
                    // A listener lock held during registration would deadlock this callback.
                    trace.add(worker.submit(() -> supervisor.getTasks().size()).get(5, TimeUnit.SECONDS));
                } catch (Exception failed) {
                    throw new AssertionError(failed);
                }
            };
            supervisor.monitor(task);
            supervisor.monitor(task);
            assert worker.submit(task::complete).get(5, TimeUnit.SECONDS);
            trace.add(supervisor.getTasks().size());
            supervisor.monitor(task);
            trace.add(supervisor.getTasks().size());
            assert supervisor.getTasks().isEmpty();
        }
        record("worker", trace);
    }

    public static void main(String[] args) throws Exception {
        progress();
        iterate();
        futures();
        concurrent();
    }
}
