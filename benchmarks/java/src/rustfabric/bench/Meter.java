package rustfabric.bench;

import com.sun.management.OperatingSystemMXBean;
import com.sun.management.ThreadMXBean;
import java.lang.management.BufferPoolMXBean;
import java.lang.management.GarbageCollectorMXBean;
import java.lang.management.ManagementFactory;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.SplittableRandom;

/**
 * In-process instrumentation for generated mods with their own entrypoints.
 * Time complete batches and report allocations on the measuring thread. Use
 * JMH for stand-alone kernels whenever an independent benchmark is practical.
 */
public final class Meter {
    private Meter() {}

    @FunctionalInterface
    public interface Work {
        /** Perform exactly {@code operations} operations and return a checksum. */
        long batch(int operations) throws Throwable;
    }

    /** A comparison group must perform equivalent work in every variant. */
    public record Variant(String name, Work work) {}

    private static final ThreadMXBean THREADS =
        ManagementFactory.getPlatformMXBean(ThreadMXBean.class);
    private static final OperatingSystemMXBean OS =
        ManagementFactory.getPlatformMXBean(OperatingSystemMXBean.class);
    private static final List<GarbageCollectorMXBean> COLLECTORS =
        ManagementFactory.getGarbageCollectorMXBeans();
    private static final List<BufferPoolMXBean> POOLS =
        ManagementFactory.getPlatformMXBeans(BufferPoolMXBean.class);
    private static final int FORK = Integer.getInteger("bench.fork", 0);
    private static final int CAPACITY = Integer.getInteger("bench.capacity", 65536);
    private static final long WARM = duration("bench.warmup", 2);
    private static final long MEASURE = duration("bench.seconds", 2);
    private static volatile long sink;

    private static long duration(String key, int fallback) {
        double seconds = Double.parseDouble(System.getProperty(key, Integer.toString(fallback)));
        if (!(seconds > 0 && seconds <= 3600)) throw new IllegalArgumentException(key);
        return Math.max(1L, Math.round(seconds * 1e9));
    }

    /** Rotate the first variant across independent forks and reverse alternate rounds. */
    public static void compare(String name, int batch, Variant... variants) throws Throwable {
        compareReset(name, batch, () -> {}, variants);
    }

    /** Restores mutable input once per variant, outside its first-batch timer. */
    public static void compareReset(String name, int batch, Runnable reset, Variant... variants) throws Throwable {
        if (variants.length < 2) throw new IllegalArgumentException("Expected at least two variants");
        int direction = (FORK / variants.length) % 2 == 0 ? 1 : -1;
        for (int i = 0; i < variants.length; ++i) {
            var variant = variants[Math.floorMod(FORK + i * direction, variants.length)];
            reset.run();
            run(name, variant.name, batch, variant.work);
        }
    }

    private static long callerBytes() {
        if (THREADS == null || !THREADS.isThreadAllocatedMemorySupported()
                || !THREADS.isThreadAllocatedMemoryEnabled()) return -1;
        return THREADS.getCurrentThreadAllocatedBytes();
    }

    private static long processCpu() {
        return OS == null ? -1 : OS.getProcessCpuTime();
    }

    private static long diff(long end, long start) {
        return end < 0 || start < 0 ? -1 : end - start;
    }

    private static long gc(boolean duration) {
        long total = 0;
        for (int i = 0; i < COLLECTORS.size(); ++i) {
            var bean = COLLECTORS.get(i);
            long n = duration ? bean.getCollectionTime() : bean.getCollectionCount();
            if (n < 0) return -1;
            total += n;
        }
        return total;
    }

    private static long direct() {
        for (var pool : POOLS) {
            if (pool.getName().equals("direct")) return pool.getMemoryUsed();
        }
        return -1;
    }

    private static final class Trial {
        final long[] samples = new long[CAPACITY];
        long count, nanos, elapsed, checksum, bytes, cpu, collections, gcMillis;

        void execute(Work work, int batch, long duration) throws Throwable {
            var rng = new SplittableRandom(0x1623L + FORK);
            long n = 0, total = 0, result = 0;
            long gcBefore = gc(false);
            long millisBefore = gc(true);
            long processBefore = processCpu();
            long allocatedBefore = callerBytes();
            long start = System.nanoTime();
            do {
                long begin = System.nanoTime();
                long value = work.batch(batch);
                long time = System.nanoTime() - begin;
                total += time;
                result = Long.rotateLeft(result, 17) ^ value;
                long index = n < samples.length ? n : rng.nextLong(n + 1);
                if (index < samples.length) samples[(int) index] = time;
                ++n;
            } while (System.nanoTime() - start < duration);
            elapsed = System.nanoTime() - start;
            bytes = diff(callerBytes(), allocatedBefore);
            cpu = diff(processCpu(), processBefore);
            collections = diff(gc(false), gcBefore);
            gcMillis = diff(gc(true), millisBefore);
            sink = result;
            checksum = result;
            nanos = total;
            count = n;
        }
    }

    private static void checkLabel(String label) {
        if (!label.matches("[a-zA-Z0-9_./+=:-]+")) {
            throw new IllegalArgumentException("Invalid benchmark name or variant " + label);
        }
    }

    /**
     * The first batch is an equivalence probe. Each call must start with the same
     * inputs in every variant of the group. Prepare fixtures outside the body and
     * make the checksum depend on all outputs, including the last operation.
     */
    public static void run(String name, String variant, int batch, Work work) throws Throwable {
        checkLabel(name);
        checkLabel(variant);
        if (batch < 1 || CAPACITY < 1 || CAPACITY > 1_000_000) {
            throw new IllegalArgumentException("Invalid batch size or sample capacity");
        }
        var trial = new Trial();
        long begin = System.nanoTime();
        long verify = work.batch(batch);
        long first = System.nanoTime() - begin;
        trial.execute(work, batch, WARM);
        long warmup = trial.count;
        // Align external pressure and profiler traces without putting any
        // wall-clock reads in a timed batch. Durations use nanoTime only.
        long beginMillis = System.currentTimeMillis();
        trial.execute(work, batch, MEASURE);
        long endMillis = System.currentTimeMillis();
        long heap = ManagementFactory.getMemoryMXBean().getHeapMemoryUsage().getUsed();
        var samples = Arrays.copyOf(trial.samples, (int) Math.min(trial.count, CAPACITY));
        String row = String.format(Locale.ROOT, "{\"schema\":1,\"case\":\"%s\",\"variant\":\"%s\","
            + "\"fork\":%d,\"batch\":%d,\"verify\":%d,\"first_ns\":%d,"
            + "\"warmup_batches\":%d,\"batches\":%d,\"checksum\":%d,\"timed_ns\":%d,"
            + "\"begin_ms\":%d,\"end_ms\":%d,\"wall_ns\":%d,"
            + "\"caller_bytes\":%d,\"process_cpu_ns\":%d,\"gc_count\":%d,"
            + "\"gc_ms\":%d,\"heap_bytes\":%d,\"direct_bytes\":%d,\"samples_ns\":%s}%n",
            name, variant, FORK, batch, verify, first, warmup, trial.count, trial.checksum,
            trial.nanos, beginMillis, endMillis, trial.elapsed, trial.bytes,
            trial.cpu, trial.collections, trial.gcMillis,
            heap, direct(), Arrays.toString(samples));
        // JVM diagnostics can interleave with application output mid-record.
        String results = System.getProperty("bench.results");
        if (results == null) System.out.print("RF_BENCH " + row);
        else Files.writeString(Path.of(results), row, StandardOpenOption.CREATE, StandardOpenOption.APPEND);
    }
}
