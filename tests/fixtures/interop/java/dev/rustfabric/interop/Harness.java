package dev.rustfabric.interop;

import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SymbolLookup;
import java.util.Arrays;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;

import static java.lang.foreign.ValueLayout.*;
import static net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.*;

public final class Harness {
    private static native void configure(int mode);
    private static native long calls();
    private static native int step(int value);
    private static native long sum(byte[] data);
    private static volatile long sink;

    private static void check(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    public static void main(String[] args) throws Throwable {
        int count = Integer.parseInt(args[0]);
        Class.forName("dev.rustfabric.interop.NativeBridge");
        boolean tasks = args[1].equals("tasks");
        configure(tasks ? -count : count);
        var initializer = new InteropClient();
        initializer.onInitializeClient();
        initializer.onInitializeClient();
        Minecraft client = new Minecraft();
        var tick = END_CLIENT_TICK.handler();
        if (System.getenv("RUST_FABRIC_PROBE") != null) {
            String mode = args[1];
            int n = mode.startsWith("heavy") ? 20 : count == 1 ? 1_000_000 : count == 10 ? 10_000 : 500;
            measure(mode + " callbacks x" + count, n, steps -> {
                int before = client.reads;
                for (int i = 0; i < steps; i++) tick.onEndTick(client);
                int reads = client.reads - before;
                check(reads == (mode.equals("read") ? steps : 0), "Unexpected number of Java reads");
                return reads;
            });
            return;
        }
        if (tasks && count > 1) {
            client.onRead = () -> START_CLIENT_TICK.handler().onStartTick(client);
        }
        tick.onEndTick(client);
        client.onRead = null;
        check(calls() == count, "Unexpected Rust callback count");
        if (tasks) {
            check(client.reads == 1, "Expected one game-thread read for all listeners");
            client.fail = true;
            try {
                tick.onEndTick(client);
                throw new AssertionError("Expected a forwarded exception");
            } catch (RuntimeException expected) {
                check(expected.toString().contains("deliberate Java failure"), expected.toString());
            }
            client.fail = false;
            configure(5);
            try {
                tick.onEndTick(client);
                throw new AssertionError("Expected a contained worker panic");
            } catch (RuntimeException expected) {
                check(expected.toString().contains("deliberate worker failure"), expected.toString());
            }
            configure(0);
            tick.onEndTick(client);
            check(calls() == count, "Parallel dispatch failed to recover");
            check(client.reads == 4, "Cache survived an event or getter ran more than once");
            System.out.println("JNI task checks passed for " + count + " callback(s)");
            return;
        }
        if (args[1].equals("check")) {
            // No successful dispatch may intervene between the failure and
            // the first use of the newly registered adapter.
            configure(6);
            client.fail = true;
            try {
                tick.onEndTick(client);
                throw new AssertionError("Expected a getter failure after registration");
            } catch (RuntimeException expected) {
                check(expected.toString().contains("deliberate Java failure"), expected.toString());
            } finally {
                client.fail = false;
            }
            check(calls() == 1, "Unexpected calls after registration failure");
            START_CLIENT_TICK.handler().onStartTick(client);
            check(calls() == 2, "Registration lost when the getter threw");
            configure(1);
            tick.onEndTick(client);
            START_CLIENT_TICK.handler().onStartTick(client);
            check(calls() == count + 2, "Unexpected listener count after another registration");
            configure(2);
            client.player = new LocalPlayer();
            tick.onEndTick(client);
            check(calls() == count, "Reference stress failed");
            configure(3);
            client.fail = true;
            try {
                tick.onEndTick(client);
                throw new AssertionError("Expected the Java exception");
            } catch (RuntimeException expected) {
                check(expected.toString().contains("deliberate Java failure"), expected.toString());
            }
            configure(4);
            try {
                tick.onEndTick(client);
                throw new AssertionError("Expected a contained Rust panic");
            } catch (RuntimeException expected) {
                check(expected.toString().contains("deliberate Rust listener failure"), expected.toString());
            }
            configure(0);
            client.fail = false;
            tick.onEndTick(client);
            check(calls() == count, "Dispatcher failed to recover");
            try {
                FailureProbe.payload(1);
                throw new AssertionError("Expected a contained Panama panic");
            } catch (IllegalStateException expected) {
                check(expected.getMessage().endsWith("failed (-1)"), expected.toString());
            }
            check(FailureProbe.payload(0) == 1, "Panic payload was leaked or dropped twice");
            System.out.println("JNI checks passed with " + count + " listeners");
            return;
        }
        configure(0);
        int iterations = Math.max(10_000, 2_000_000 / count);
        measure("local callbacks x" + count, iterations, n -> {
            long before = calls();
            for (int i = 0; i < n; i++) tick.onEndTick(client);
            long delta = calls() - before;
            check(delta == (long) n * count, "Dropped or duplicated events");
            return delta;
        });
        if (count != 1) return;
        configure(3);
        measure("event with cached JNI getter", iterations, n -> {
            for (int i = 0; i < n; i++) tick.onEndTick(client);
            return calls();
        });
        compareCalls();
    }

    @FunctionalInterface
    private interface Work { long run(int n) throws Throwable; }

    private static void measure(String label, int n, Work work) throws Throwable {
        double[] samples = new double[7];
        for (int i = -3; i < samples.length; i++) {
            long start = System.nanoTime();
            sink = work.run(n);
            if (i >= 0) samples[i] = (System.nanoTime() - start) / (double)n;
        }
        Arrays.sort(samples);
        System.out.printf(java.util.Locale.ROOT, "%-34s %8.2f ns/op%n", label, samples[3]);
    }

    @SuppressWarnings("restricted")
    private static void compareCalls() throws Throwable {
        var symbols = SymbolLookup.loaderLookup();
        var linker = Linker.nativeLinker();
        var scalar = linker.downcallHandle(symbols.findOrThrow("interop_step"),
            FunctionDescriptor.of(JAVA_INT, JAVA_INT));
        check((int) scalar.invokeExact(10) == step(10) && step(10) == 311, "Scalar mismatch");
        measure("Java scalar", 5_000_000, n -> {
            int v = 1;
            for (int i = 0; i < n; i++) v = 31 * v + 1;
            return v;
        });
        measure("JNI scalar", 5_000_000, n -> {
            int v = 1;
            for (int i = 0; i < n; i++) v = step(v);
            return v;
        });
        measure("Panama scalar", 5_000_000, n -> {
            int v = 1;
            for (int i = 0; i < n; i++) v = (int) scalar.invokeExact(v);
            return v;
        });
        try (var arena = Arena.ofConfined()) {
            byte[] input = new byte[4096];
            for (int i = 0; i < input.length; i++) input[i] = (byte) i;
            var memory = arena.allocate(input.length);
            memory.copyFrom(MemorySegment.ofArray(input));
            var bulk = linker.downcallHandle(symbols.findOrThrow("interop_sum"),
                FunctionDescriptor.of(JAVA_LONG, ADDRESS));
            check((long) bulk.invokeExact(memory) == sum(input) && sum(input) == 522240, "Bulk mismatch");
            measure("JNI byte[] copy + sum 4096", 50_000, n -> {
                long v = 0;
                for (int i = 0; i < n; i++) v += sum(input);
                return v;
            });
            measure("Panama segment sum 4096", 50_000, n -> {
                long v = 0;
                for (int i = 0; i < n; i++) v += (long) bulk.invokeExact(memory);
                return v;
            });
        }
    }
}
