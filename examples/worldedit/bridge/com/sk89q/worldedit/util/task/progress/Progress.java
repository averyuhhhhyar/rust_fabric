// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.task.progress;

import dev.rustfabric.worldedit.TaskProgress;
import java.util.Arrays;
import java.util.Collection;
import java.util.function.Function;
import java.util.stream.DoubleStream;

public abstract class Progress {
    private Progress() {}

    private static final class Snapshot extends Progress {
        private final boolean unknown;
        private final double value;

        Snapshot(boolean unknown, double value) {
            this.unknown = unknown;
            this.value = value;
        }

        @Override public boolean isIndeterminate() { return unknown; }
        @Override public double getProgress() { return value; }
    }

    private static final Progress COMPLETE = new Snapshot(false, 1);
    private static final Progress UNKNOWN = new Snapshot(true, 0);

    public abstract boolean isIndeterminate();
    public abstract double getProgress();

    public static Progress indeterminate() { return UNKNOWN; }
    public static Progress completed() { return COMPLETE; }
    public static Progress of(double value) {
        return new Snapshot(false, value == 0 ? value : Math.clamp(value, 0.0, 1.0));
    }

    public static Progress split(Progress... values) {
        return split(Arrays.asList(values));
    }

    public static Progress split(Collection<Progress> values) {
        return read(values, Function.identity());
    }

    public static Progress splitObservables(ProgressObservable... sources) {
        return splitObservables(Arrays.asList(sources));
    }

    public static Progress splitObservables(Collection<? extends ProgressObservable> sources) {
        return read(sources, ProgressObservable::getProgress);
    }

    private static <T> Progress read(Collection<T> sources, Function<? super T, Progress> sample) {
        var values = DoubleStream.builder();
        for (var source : sources) {
            var snapshot = sample.apply(source);
            if (snapshot.isIndeterminate()) return UNKNOWN;
            values.add(snapshot.getProgress());
        }
        return of(TaskProgress.combine(values.build().toArray()));
    }
}
