package dev.rustfabric.ticks;

import java.lang.foreign.MemorySegment;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.LockSupport;
import net.minecraft.client.Minecraft;
import net.minecraft.server.MinecraftServer;

import static net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.END_CLIENT_TICK;
import static net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents.END_SERVER_TICK;

/** Check the unmodified adapter and real Rust publisher. Workers only inspect subscription metadata. */
public final class Publication {
    private static final int EVENTS = 256;
    private final MethodHandle count;
    private final MethodHandle read;
    private final int event;
    private final CountDownLatch started = new CountDownLatch(1);
    private volatile boolean done;

    private Publication() throws Throwable {
        Class<?> type = Class.forName("dev.rustfabric.ticks.NativeBridge$Registrations");
        var access = MethodHandles.privateLookupIn(type, MethodHandles.lookup());
        var segment = (MemorySegment) access.findStaticGetter(type, "COUNTS", MemorySegment.class).invokeExact();
        check(segment.isReadOnly() && segment.isNative() && segment.address() % Integer.BYTES == 0
            && segment.byteSize() >= 2L * EVENTS * Integer.BYTES, "Wrong publication ABI");
        count = access.findStatic(type, "count", MethodType.methodType(int.class, int.class));
        read = access.findStatic(type, "read", MethodType.methodType(int[].class, int.class));
        int found = -1;
        for (int i = 0; i < EVENTS; ++i) {
            if (acquire(i) == 0) continue;
            check(found == -1, "Unexpected second event");
            found = i;
        }
        check(found >= 0, "No active event");
        event = found;
    }

    private static void check(boolean value, String reason) {
        if (!value) throw new AssertionError(reason);
    }

    private int acquire(int index) {
        try {
            return (int) count.invokeExact(index);
        } catch (Throwable error) {
            throw new AssertionError(error);
        }
    }

    private int[] groups() {
        try {
            return (int[]) read.invokeExact(event);
        } catch (Throwable error) {
            throw new AssertionError(error);
        }
    }

    private int observeRegistration() {
        int largest = 1;
        long start = System.nanoTime();
        while (true) {
            int published = acquire(event);
            int[] snapshot = groups();
            check(largest <= published && snapshot.length >= published && snapshot.length <= 137,
                "Unpublished or incomplete registration");
            for (int i = 1; i < snapshot.length; ++i) {
                check((snapshot[i] == snapshot[0]) == (i == 1), "Corrupt predicate identity");
                if (i > 2) check(snapshot[i] == snapshot[2], "Inconsistent predicate group");
            }
            largest = published;
            if (largest == 137) return largest;
            started.countDown();
            check(System.nanoTime() - start < 10_000_000_000L, "Registration deadline");
            Thread.onSpinWait();
        }
    }

    private void dynamic() throws Exception {
        check(acquire(event) == 1, "Initial registration");
        var client = new Minecraft();
        client.player.sneak = true;
        client.player.sprint = true;
        try (var pool = Executors.newSingleThreadExecutor()) {
            var reader = pool.submit(this::observeRegistration);
            check(started.await(5, TimeUnit.SECONDS), "Observer startup");
            END_CLIENT_TICK.handler().onEndTick(client);
            check(reader.get(10, TimeUnit.SECONDS) == 137, "Missing final registrations");
        }
        for (int i = 1; i < 137; ++i) check(Trace.hits(i) == 0, "Late listener ran early");
        END_CLIENT_TICK.handler().onEndTick(client);
        for (int i = 0; i < 137; ++i) check(Trace.hits(i) == 1, "Wrong invocation count");
        System.out.println("Publication passed with 137 listener registrations");
    }

    private long observeSignals() {
        long reads = 0;
        do {
            int signals = acquire(EVENTS + event);
            check(signals >= 0 && signals <= 2, "Signal count out of bounds");
            if (++reads == 1) started.countDown();
            if ((reads & 255) == 0) LockSupport.parkNanos(10_000L);
        } while (!done);
        return reads;
    }

    private void awaitSignals(int expected) {
        // Do not call Trace on the waiting thread. Only the shipped Java
        // acquire operation observes the worker's publication in this loop.
        long start = System.nanoTime();
        int last = 0;
        for (int n = 0; ; ++n) {
            int signals = acquire(EVENTS + event);
            if (signals == expected) return;
            check(signals >= last && signals < expected, "Lost or duplicated signal");
            check(System.nanoTime() - start < 5_000_000_000L, "Worker publication deadline");
            last = signals;
            if ((n & 255) == 255) LockSupport.parkNanos(10_000L);
            else Thread.onSpinWait();
        }
    }

    private void ready() throws Exception {
        var tick = END_SERVER_TICK.handler();
        var server = new MinecraftServer();
        long left = 0, right = 0, asynchronous = 0;
        try (var pool = Executors.newSingleThreadExecutor()) {
            var reader = pool.submit(this::observeSignals);
            try {
                check(started.await(5, TimeUnit.SECONDS), "Observer startup");
                for (int i = 0; i < 10_000; ++i) {
                    boolean a = i % 5 != 1, b = (i % 5 == 1 || i % 5 == 2 || i % 5 == 4);
                    boolean cancel = i % 5 >= 3;
                    boolean async = i % 2 == 0;
                    if (a) Trace.submit(async ? 3 : 0);
                    if (b) Trace.submit(1);
                    awaitSignals((a ? 1 : 0) + (b ? 1 : 0));
                    if (cancel) {
                        Trace.submit(2);
                        check(acquire(EVENTS + event) == (b ? 1 : 0), "Cancellation lost a signal");
                    }
                    tick.onEndTick(server);
                    tick.onEndTick(server);
                    if (a && !cancel) {
                        ++left;
                        if (async) ++asynchronous;
                    }
                    if (b) ++right;
                    check(acquire(EVENTS + event) == 0, "Ready queue did not clear");
                    check(Trace.hits(0) == left && Trace.hits(1) == right, "Listener count");
                    check(Trace.hits(2) == left - asynchronous && Trace.hits(3) == right,
                        "Lost Rayon result");
                    check(Trace.hits(4) == asynchronous, "Lost Tokio result");
                }
            } finally {
                done = true;
            }
            long reads = reader.get(5, TimeUnit.SECONDS);
            System.out.println("Publication passed with " + (left + right) + " results and " + reads + " reads");
        }
    }

    public static void main(String[] args) throws Throwable {
        new TickChecksClient().onInitializeClient();
        var publication = new Publication();
        switch (args[0]) {
            case "dynamic" -> publication.dynamic();
            case "ready" -> publication.ready();
            default -> throw new IllegalArgumentException(args[0]);
        }
    }
}
