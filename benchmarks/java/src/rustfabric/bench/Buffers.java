package rustfabric.bench;

import io.netty.buffer.ByteBuf;
import io.netty.buffer.PooledByteBufAllocator;
import io.netty.buffer.Unpooled;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Random;
import java.util.concurrent.CompletableFuture;
import org.agrona.ExpandableArrayBuffer;
import org.agrona.ExpandableDirectByteBuffer;
import org.agrona.MutableDirectBuffer;
import org.agrona.concurrent.UnsafeBuffer;

import static rustfabric.bench.Meter.Variant;

/** Two copies through reusable storage. Includes no native callback, codec or transport. */
public final class Buffers {
    private static final int PAD = 8;
    private static final byte GUARD = 53;
    private final byte[] input, output;
    private final int bytes;

    private final boolean checkOnly;
    private int checked;

    private Buffers(int bytes, boolean checkOnly) {
        this.checkOnly = checkOnly;
        if (bytes < 0 || bytes > 64 * 1024 * 1024) throw new IllegalArgumentException("Expected 0 to 64 MiB");
        this.bytes = bytes;
        input = new byte[bytes + 2 * PAD];
        output = input.clone();
    }

    @FunctionalInterface
    private interface Copy {
        void run();
    }

    private Variant variant(String name, Copy copy) {
        return new Variant(name, count -> {
            long sum = 0;
            for (int i = 0; i < count; ++i) {
                int probe = bytes == 0 ? 0 : PAD + (i * 127) % bytes;
                if (bytes != 0) input[probe]++;
                copy.run();
                sum += output[probe];
            }
            return sum;
        });
    }

    private void verify() {
        if (!Arrays.equals(input, PAD, bytes + PAD, output, PAD, bytes + PAD))
            throw new AssertionError("Different staging results");
        for (int i = 0; i < PAD; ++i)
            if (output[i] != GUARD || output[output.length - i - 1] != GUARD)
                throw new AssertionError("Overwrote a guard byte");
    }

    private void reset() {
        new Random(1943).nextBytes(input);
        Arrays.fill(output, GUARD);
    }

    private void compare(String mode, Variant... variants) throws Throwable {
        for (var variant : variants) {
            reset();
            variant.work().batch(3);
            verify();
        }
        if (checkOnly) {
            checked += variants.length;
            return;
        }
        int batch = Math.clamp(16 * 1024 / Math.max(1, bytes), 1, 512);
        Meter.compareReset("buffer/" + mode + "/" + bytes, batch, () -> {
            verify();
            reset();
        }, variants);
        verify();
    }

    private Variant array() {
        byte[] data = new byte[input.length];
        return variant("array", () -> {
            System.arraycopy(input, PAD, data, PAD, bytes);
            System.arraycopy(data, PAD, output, PAD, bytes);
        });
    }

    private Variant nio(String name, ByteBuffer data) {
        return variant(name, () -> {
            data.put(PAD, input, PAD, bytes);
            data.get(PAD, output, PAD, bytes);
        });
    }

    private Variant segment(String name, MemorySegment data) {
        var source = MemorySegment.ofArray(input);
        var destination = MemorySegment.ofArray(output);
        return variant(name, () -> {
            MemorySegment.copy(source, PAD, data, PAD, bytes);
            MemorySegment.copy(data, PAD, destination, PAD, bytes);
        });
    }

    private void jdk() throws Throwable {
        int size = input.length;
        MemorySegment confined, shareable;
        try (var local = Arena.ofConfined(); var shared = Arena.ofShared()) {
            confined = local.allocate(size, 64);
            shareable = shared.allocate(size, 64);
            if (checkOnly) {
                CompletableFuture.runAsync(() -> {
                    Thread worker = Thread.currentThread();
                    if (confined.isAccessibleBy(worker) || !shareable.isAccessibleBy(worker))
                        throw new AssertionError("Wrong segment ownership");
                }).join();
            }
            compare("jdk", array(), nio("heap", ByteBuffer.allocate(size)),
                nio("direct", ByteBuffer.allocateDirect(size)),
                segment("segment-array", MemorySegment.ofArray(new byte[size])),
                segment("segment-confined", confined), segment("segment-shared", shareable));
        }
        if (checkOnly && (confined.scope().isAlive() || shareable.scope().isAlive()))
            throw new AssertionError("A segment outlived its arena");
    }

    private Variant netty(String name, ByteBuf data) {
        return variant(name, () -> {
            data.setBytes(PAD, input, PAD, bytes);
            data.getBytes(PAD, output, PAD, bytes);
        });
    }

    private static final class BuffersToRelease implements AutoCloseable {
        private final ArrayList<ByteBuf> owned = new ArrayList<>();
        private final ArrayList<ByteBuf> borrowed = new ArrayList<>();

        private <T extends ByteBuf> T own(T data) {
            owned.add(data);
            return data;
        }

        private ByteBuf composite(int size) {
            var data = own(Unpooled.compositeBuffer(2));
            var left = Unpooled.wrappedBuffer(new byte[size / 2]);
            var right = Unpooled.wrappedBuffer(new byte[size - size / 2]);
            // Netty takes ownership of both references, including on failure.
            data.addComponents(true, left, right);
            borrowed.add(left);
            borrowed.add(right);
            return data;
        }

        @Override public void close() {
            boolean clean = true;
            for (var data : owned) clean &= data.release() && data.refCnt() == 0;
            for (var component : borrowed) clean &= component.refCnt() == 0;
            if (!clean) throw new AssertionError("Unreleased Netty buffer");
        }
    }

    private void netty() throws Throwable {
        int size = input.length;
        var pool = PooledByteBufAllocator.DEFAULT;
        try (var buffers = new BuffersToRelease()) {
            compare("netty", nio("direct", ByteBuffer.allocateDirect(size)),
                netty("pooled-heap", buffers.own(pool.heapBuffer(size, size))),
                netty("pooled-direct", buffers.own(pool.directBuffer(size, size))),
                netty("heap", buffers.own(Unpooled.buffer(size, size))),
                netty("unpooled-direct", buffers.own(Unpooled.directBuffer(size, size))),
                netty("composite-heap", buffers.composite(size)));
        }
    }

    private Variant agrona(String name, MutableDirectBuffer data) {
        return variant(name, () -> {
            data.putBytes(PAD, input, PAD, bytes);
            data.getBytes(PAD, output, PAD, bytes);
        });
    }

    private void agrona() throws Throwable {
        int size = input.length;
        compare("agrona", array(), nio("direct", ByteBuffer.allocateDirect(size)),
            agrona("fixed-heap", new UnsafeBuffer(new byte[size])),
            agrona("fixed-direct", new UnsafeBuffer(ByteBuffer.allocateDirect(size))),
            agrona("grow-heap", new ExpandableArrayBuffer(8)),
            agrona("grow-direct", new ExpandableDirectByteBuffer(8)));
    }

    private static void verifyReleaseOnFailure() {
        var failure = new IllegalStateException("Interrupted setup");
        try (var buffers = new BuffersToRelease()) {
            buffers.composite(17);
            throw failure;
        } catch (IllegalStateException error) {
            // A failed close is suppressed on the original exception.
            if (error != failure || error.getSuppressed().length != 0) throw error;
        }
    }

    public static void main(String[] args) throws Throwable {
        if (args.length == 1 && args[0].equals("verify")) {
            int total = 0;
            for (int size : new int[] {0, 1, 7, 8, 9, 136, 4095, 4097}) {
                var experiment = new Buffers(size, true);
                experiment.jdk();
                experiment.netty();
                total += experiment.checked;
            }
            verifyReleaseOnFailure();
            System.out.println("RF_CHECK Buffers " + total);
            return;
        }
        if (args.length < 2) throw new IllegalArgumentException("Supply a mode and byte counts");
        for (int i = 1; i < args.length; ++i) {
            var experiment = new Buffers(Integer.parseInt(args[i]), false);
            switch (args[0]) {
                case "jdk" -> experiment.jdk();
                case "netty" -> experiment.netty();
                case "agrona" -> experiment.agrona();
                default -> throw new IllegalArgumentException("Expected jdk, netty or agrona");
            }
        }
    }
}
