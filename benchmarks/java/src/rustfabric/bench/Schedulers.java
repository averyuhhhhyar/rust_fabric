package rustfabric.bench;

import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.SymbolLookup;
import java.lang.invoke.MethodHandle;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

import static java.lang.foreign.ValueLayout.JAVA_INT;
import static java.lang.foreign.ValueLayout.JAVA_LONG;
import static rustfabric.bench.Meter.Variant;

/** Only benchmark code waits on completions. Never do so inside a game callback. */
@SuppressWarnings("restricted")
public final class Schedulers {
    private static final int LIMIT = 128;

    static {
        System.load(Path.of(System.getProperty("bench.library")).toAbsolutePath().toString());
    }

    private static MethodHandle downcall(String symbol, FunctionDescriptor descriptor) {
        return Linker.nativeLinker().downcallHandle(SymbolLookup.loaderLookup().find(symbol).orElseThrow(),
            descriptor);
    }

    private static final MethodHandle RUST = downcall("bench_schedule",
        FunctionDescriptor.of(JAVA_LONG, JAVA_INT, JAVA_INT, JAVA_INT, JAVA_INT));
    private static final MethodHandle STEP = downcall("interop_step", FunctionDescriptor.of(JAVA_INT, JAVA_INT));

    @FunctionalInterface
    private interface Work {
        int apply(int value) throws Exception;
    }

    @FunctionalInterface
    private interface Batch {
        long apply(int seed) throws Throwable;
    }

    private final int jobs;
    private int cursor;

    private Schedulers(int jobs) {
        if (jobs < 1 || jobs > LIMIT) throw new IllegalArgumentException("Use 1–128 jobs");
        this.jobs = jobs;
    }

    private static int compute(int value, int iterations) {
        for (int i = 0; i < iterations; ++i) value = Integer.rotateLeft(value, 7) * 31 + 1;
        return value;
    }

    private static int nativeStep(int value) {
        try {
            return (int) STEP.invokeExact(value);
        } catch (Throwable failure) {
            throw new AssertionError(failure);
        }
    }

    private static long contribution(int slot, int result) {
        return (slot + 1L) * Integer.toUnsignedLong(result);
    }

    private long direct(int seed, Work work) throws Exception {
        long checksum = 0;
        for (int slot = 0; slot < jobs; ++slot) checksum += contribution(slot, work.apply(seed + slot));
        return checksum;
    }

    private long execute(int seed, ExecutorService executor, Work work) throws Exception {
        // The previous batch must be drained before any new submit.
        var results = new ArrayList<Future<Integer>>(jobs);
        for (int i = 0; i < jobs; ++i) {
            int input = seed + i;
            results.add(executor.submit(() -> work.apply(input)));
        }
        long checksum = 0;
        for (int slot = 0; slot < jobs; ++slot)
            checksum += contribution(slot, results.get(slot).get(10, TimeUnit.SECONDS));
        return checksum;
    }

    private long nativeBatch(int mode, int seed, int iterations) throws Throwable {
        long result = (long) RUST.invokeExact(mode, seed, jobs, iterations);
        if (result < 0) throw new AssertionError("Native batch failed");
        return result;
    }

    private Variant variant(String name, Batch batch, Work oracle) throws Throwable {
        for (int seed : new int[] {0, -1, Integer.MAX_VALUE, 4359}) {
            if (batch.apply(seed) != direct(seed, oracle)) throw new AssertionError(name + " at seed " + seed);
        }
        return new Variant(name, count -> {
            long checksum = 0;
            for (int i = 0; i < count; ++i) checksum += batch.apply(cursor++);
            return checksum;
        });
    }

    private void compute(ExecutorService pool, ExecutorService virtual, int iterations) throws Throwable {
        // Tokio receives only immediately ready, tiny futures. Larger loops
        // measure Rayon CPU jobs separately from the native scalar control.
        Work work = value -> compute(value, iterations);
        var cases = new ArrayList<Variant>();
        cases.add(variant("direct", seed -> direct(seed, work), work));
        cases.add(variant("platform", seed -> execute(seed, pool, work), work));
        cases.add(variant("virtual", seed -> execute(seed, virtual, work), work));
        cases.add(variant("rust", seed -> nativeBatch(0, seed, iterations), work));
        cases.add(variant("rayon", seed -> nativeBatch(1, seed, iterations), work));
        if (iterations <= 64) cases.add(variant("tokio", seed -> nativeBatch(2, seed, iterations), work));
        Meter.compareReset("scheduler/compute/" + jobs + "/" + iterations, 1, () -> cursor = 0,
            cases.toArray(Variant[]::new));
    }

    private void javaTasks(ExecutorService pool, ExecutorService virtual, String name, Work work, Work oracle)
            throws Throwable {
        Meter.compareReset("scheduler/" + name + "/" + jobs, 1, () -> cursor = 0,
            variant("direct", seed -> direct(seed, work), oracle),
            variant("platform", seed -> execute(seed, pool, work), oracle),
            variant("virtual", seed -> execute(seed, virtual, work), oracle));
    }

    private static void cancellation(ExecutorService executor, boolean virtual) throws Exception {
        var started = new CountDownLatch(1);
        var stopped = new CountDownLatch(1);
        var interrupted = new AtomicBoolean();
        var task = executor.submit(() -> {
            if (Thread.currentThread().isVirtual() != virtual) throw new AssertionError("Wrong thread type");
            started.countDown();
            try {
                new CountDownLatch(1).await();
            } catch (InterruptedException expected) {
                interrupted.set(true);
            } finally {
                stopped.countDown();
            }
        });
        if (!started.await(5, TimeUnit.SECONDS) || !task.cancel(true)
                || !stopped.await(5, TimeUnit.SECONDS) || !interrupted.get() || !task.isCancelled())
            throw new AssertionError("Failed to cancel submitted work");
        if (!executor.submit(() -> true).get(5, TimeUnit.SECONDS))
            throw new AssertionError("Capacity did not recover");
    }

    public static void main(String[] args) throws Throwable {
        int workers = Math.clamp(Runtime.getRuntime().availableProcessors(), 1, 8);
        var pool = new ThreadPoolExecutor(workers, workers, 0L, TimeUnit.MILLISECONDS,
            new ArrayBlockingQueue<>(LIMIT));
        var virtual = Executors.newVirtualThreadPerTaskExecutor();
        try (pool; virtual) {
            pool.prestartAllCoreThreads();
            cancellation(pool, false);
            cancellation(virtual, true);
            for (int jobs : new int[] {1, 16, 128}) {
                var batch = new Schedulers(jobs);
                for (int iterations : new int[] {0, 64, 4096})
                    batch.compute(pool, virtual, iterations);
                batch.javaTasks(pool, virtual, "downcall", Schedulers::nativeStep, x -> x * 31 + 1);
                if (jobs <= 16) batch.javaTasks(pool, virtual, "blocked", value -> {
                    Thread.sleep(1);
                    return value;
                }, value -> value);
            }
        }
        if (!pool.isTerminated() || !virtual.isTerminated()) throw new AssertionError("Unfinished workers");
    }
}
