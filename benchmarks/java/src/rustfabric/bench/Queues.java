package rustfabric.bench;

import com.sun.management.ThreadMXBean;
import java.lang.management.ManagementFactory;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Queue;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.Callable;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.locks.LockSupport;
import org.HdrHistogram.Histogram;
import org.jctools.queues.MpmcArrayQueue;
import org.jctools.queues.MpscArrayQueue;
import org.jctools.queues.SpmcArrayQueue;
import org.jctools.queues.SpscArrayQueue;

/** Bounded task transport. Each queue receives a supported producer and consumer topology. */
public final class Queues {
    private static final int CAPACITY = 256;
    private static final int MESSAGES = 8192;
    private static final ThreadMXBean THREADS = ManagementFactory.getPlatformMXBean(ThreadMXBean.class);

    private static final class Message {
        final int id;
        int result;
        long sent;

        Message(int id) { this.id = id; }
    }

    private static final Message END = new Message(-1);

    private enum Kind {
        BLOCKING, LINKED, SPSC, MPSC, SPMC, MPMC;

        boolean supports(int producers, int consumers) {
            return switch (this) {
                case SPSC -> producers == 1 && consumers == 1;
                case MPSC -> consumers == 1;
                case SPMC -> producers == 1;
                default -> true;
            };
        }
    }

    private static final class Channel {
        private final Queue<Message> queue;
        private final Semaphore space;

        Channel(Kind kind) {
            queue = switch (kind) {
                case BLOCKING -> new ArrayBlockingQueue<>(CAPACITY);
                case LINKED -> new ConcurrentLinkedQueue<>();
                case SPSC -> new SpscArrayQueue<>(CAPACITY);
                case MPSC -> new MpscArrayQueue<>(CAPACITY);
                case SPMC -> new SpmcArrayQueue<>(CAPACITY);
                case MPMC -> new MpmcArrayQueue<>(CAPACITY);
            };
            // The linked queue alone has no capacity bound.
            space = kind == Kind.LINKED ? new Semaphore(CAPACITY) : null;
        }

        boolean offer(Message value) {
            if (space == null) return queue.offer(value);
            if (!space.tryAcquire()) return false;
            if (queue.offer(value)) return true;
            space.release();
            return false;
        }

        Message poll() {
            Message value = queue.poll();
            if (value != null && space != null) space.release();
            return value;
        }

        void verify() {
            for (int round = 0; round < 3; ++round) {
                if (poll() != null) throw new AssertionError("Empty queue");
                for (int i = 0; i < CAPACITY; ++i)
                    if (!offer(new Message(i))) throw new AssertionError("Early full");
                if (offer(END)) throw new AssertionError("Overflow");
                for (int i = 0; i < CAPACITY; ++i)
                    if (poll().id != i) throw new AssertionError("Order");
            }
        }
    }

    private static int serial(String workload, boolean checkOnly) throws Throwable {
        var variants = new ArrayList<Meter.Variant>();
        for (Kind kind : Kind.values()) {
            var channel = new Channel(kind);
            channel.verify();
            var items = new Message[CAPACITY];
            Arrays.setAll(items, Message::new);
            if (workload.equals("full")) {
                for (Message item : items) if (!channel.offer(item)) throw new AssertionError();
            }
            Meter.Work work = switch (workload) {
                case "empty" -> n -> {
                    int wrong = 0;
                    for (int i = 0; i < n; ++i) if (channel.poll() != null) ++wrong;
                    return wrong;
                };
                case "full" -> n -> {
                    int wrong = 0;
                    for (int i = 0; i < n; ++i) if (channel.offer(END)) ++wrong;
                    return wrong;
                };
                case "pair" -> n -> {
                    long sum = 0;
                    for (int i = 0; i < n; ++i) {
                        if (!channel.offer(items[i])) throw new AssertionError();
                        sum += channel.poll().id;
                    }
                    return sum;
                };
                case "burst" -> n -> {
                    long sum = 0;
                    for (int i = 0; i < n; ++i)
                        if (!channel.offer(items[i])) throw new AssertionError();
                    for (int i = 0; i < n; ++i) sum += channel.poll().id;
                    return sum;
                };
                default -> throw new IllegalArgumentException(workload);
            };
            long expected = switch (workload) {
                case "pair", "burst" -> (CAPACITY - 1L) * CAPACITY / 2;
                default -> 0;
            };
            if (work.batch(CAPACITY) != expected) throw new AssertionError(workload);
            variants.add(new Meter.Variant(kind.name(), work));
        }
        if (!checkOnly)
            Meter.compare("queue/" + workload, CAPACITY, variants.toArray(Meter.Variant[]::new));
        return variants.size();
    }

    /** Bound retries, then park. A timed-out trial must not leave a producer blocked. */
    private static void backoff(int misses) throws InterruptedException {
        if (Thread.interrupted()) throw new InterruptedException();
        if (misses < 8) Thread.onSpinWait();
        else LockSupport.parkNanos(1_000);
    }

    private static long allocated() {
        return THREADS != null && THREADS.isThreadAllocatedMemorySupported()
            && THREADS.isThreadAllocatedMemoryEnabled() ? THREADS.getCurrentThreadAllocatedBytes() : -1;
    }

    // Inputs belong to exactly one producer. A consumer sees the result through
    // queue publication, and no input is reused until every worker has joined.
    private static final class Burst {
        private final Message[] messages = new Message[MESSAGES];
        private final List<Callable<Long>> jobs = new ArrayList<>();
        private final AtomicInteger remaining = new AtomicInteger();
        private final Channel channel;
        private final ExecutorService pool;
        private final int producers;
        private final int consumers;
        private final int[][] visits;
        private final Histogram[] latency;
        private final long[] allocation;
        private int phase;
        private boolean measure;

        Burst(ExecutorService pool, Kind kind, int producers, int consumers) {
            this.pool = pool;
            this.producers = producers;
            this.consumers = consumers;
            channel = new Channel(kind);
            channel.verify();
            Arrays.setAll(messages, Message::new);
            visits = new int[consumers][MESSAGES];
            latency = new Histogram[consumers];
            Arrays.setAll(latency, i -> new Histogram(TimeUnit.SECONDS.toNanos(30), 3));
            allocation = new long[producers + consumers];
            for (int i = 0; i < allocation.length; ++i) {
                int id = i;
                jobs.add(() -> worker(id));
            }
        }

        private void send(Message item) throws InterruptedException {
            for (int i = 0; !channel.offer(item); ++i) backoff(i);
        }

        private void produce(int producer) throws InterruptedException {
            int first = MESSAGES * producer / producers;
            int last = MESSAGES * (producer + 1) / producers;
            for (int i = first; i < last; ++i) {
                Message item = messages[i];
                item.result = (item.id * 31) ^ phase;
                if (measure) item.sent = System.nanoTime();
                send(item);
            }
            // All prior offers completed. Append one marker per consumer.
            if (remaining.decrementAndGet() == 0)
                for (int i = 0; i < consumers; ++i) send(END);
        }

        private long consume(int consumer) throws InterruptedException {
            int[] seen = visits[consumer];
            long sum = 0;
            while (true) {
                Message m;
                for (int i = 0; (m = channel.poll()) == null; ++i) backoff(i);
                if (m == END) return sum;
                if (measure) latency[consumer].recordValue(System.nanoTime() - m.sent);
                if (phase == 1) seen[m.id]++;
                if (m.result != ((m.id * 31) ^ phase)) throw new AssertionError("Stale result");
                // Simulate one cancelled completion per 32 queue entries.
                if (((m.id + phase) & 31) != 0) sum += m.result;
            }
        }

        private long worker(int id) throws InterruptedException {
            long before = measure ? allocated() : -1;
            long result = 0;
            if (id < producers) produce(id);
            else result = consume(id - producers);
            if (measure) allocation[id] = before < 0 ? -1 : allocation[id] + allocated() - before;
            return result;
        }

        private void verify(long sum) {
            long expected = 0;
            for (int i = 0; i < MESSAGES; ++i) {
                int count = 0;
                for (int[] seen : visits) count += seen[i];
                if (count != 1) throw new AssertionError("Delivery count " + count);
                if (((i + phase) & 31) != 0) expected += ((i * 31) ^ phase);
            }
            if (sum != expected) throw new AssertionError("Incorrect completion count");
        }

        long run(int count) throws Exception {
            if (count != MESSAGES) throw new IllegalArgumentException();
            ++phase;
            remaining.set(producers);
            long sum = 0;
            for (var future : pool.invokeAll(jobs, 10, TimeUnit.SECONDS)) sum += future.get();
            if (channel.poll() != null || remaining.get() != 0) throw new AssertionError("Undrained");
            if (phase == 1) verify(sum);
            return sum;
        }

        // Collect per-message latency after timing, so timestamps and allocation
        // probes cannot bias throughput. Include full-queue retry delay.
        void histogram(String context, String name) throws Exception {
            measure = true;
            int bursts = 16;
            for (int i = 0; i < bursts; ++i) run(MESSAGES);
            Histogram combined = latency[0];
            for (int i = 1; i < consumers; ++i) combined.add(latency[i]);
            if (combined.getTotalCount() != (long) bursts * MESSAGES)
                throw new AssertionError("Missing samples");
            long bytes = Arrays.stream(allocation).anyMatch(b -> b < 0)
                ? -1 : Arrays.stream(allocation).sum();
            String row = "{\"case\":\"" + context + "\",\"variant\":\"" + name
                + "\",\"worker_bytes\":" + bytes + ",\"samples\":" + combined.getTotalCount()
                + ",\"p50_ns\":" + combined.getValueAtPercentile(50)
                + ",\"p90_ns\":" + combined.getValueAtPercentile(90)
                + ",\"p95_ns\":" + combined.getValueAtPercentile(95)
                + ",\"p99_ns\":" + combined.getValueAtPercentile(99)
                + ",\"p999_ns\":" + combined.getValueAtPercentile(99.9) + "}\n";
            Files.writeString(Path.of(System.getProperty("bench.results") + ".latency"), row,
                StandardOpenOption.CREATE, StandardOpenOption.APPEND);
        }
    }

    private static int exchange(int producers, int consumers, boolean checkOnly) throws Throwable {
        String context = "queue/" + producers + "x" + consumers;
        try (var pool = Executors.newFixedThreadPool(producers + consumers)) {
            var teams = new ArrayList<Burst>();
            var variants = new ArrayList<Meter.Variant>();
            for (Kind kind : Kind.values()) {
                if (!kind.supports(producers, consumers)) continue;
                var team = new Burst(pool, kind, producers, consumers);
                teams.add(team);
                variants.add(new Meter.Variant(kind.name(), team::run));
            }
            if (checkOnly) {
                // Phase one checks delivery, publication, cancellation and the empty queue.
                for (var team : teams) team.run(MESSAGES);
                return teams.size();
            }
            Meter.compare(context, MESSAGES, variants.toArray(Meter.Variant[]::new));
            if (Boolean.getBoolean("bench.queue.latency"))
                for (int i = 0; i < teams.size(); ++i) teams.get(i).histogram(context, variants.get(i).name());
            return teams.size();
        }
    }

    public static void main(String[] args) throws Throwable {
        if (args.length == 0) throw new IllegalArgumentException("Expected serial, 1x1, 4x1, 1x4 or 4x4");
        boolean checkOnly = args.length == 1 && args[0].equals("verify");
        if (checkOnly) args = new String[] {"serial", "1x1", "4x1", "1x4", "4x4"};
        int checked = 0;
        for (String topology : args) {
            switch (topology) {
                case "serial" -> {
                    for (String workload : List.of("pair", "burst", "empty", "full"))
                        checked += serial(workload, checkOnly);
                }
                case "1x1" -> checked += exchange(1, 1, checkOnly);
                case "4x1" -> checked += exchange(4, 1, checkOnly);
                case "1x4" -> checked += exchange(1, 4, checkOnly);
                case "4x4" -> checked += exchange(4, 4, checkOnly);
                default -> throw new IllegalArgumentException(topology);
            }
        }
        if (checkOnly) System.out.println("RF_CHECK Queues " + checked);
    }
}
