package probe;

import cliplight.SectionNeighborhood;
import cliplight.SectionNeighborhood.Ticket;
import java.lang.foreign.MemorySegment;
import java.nio.ByteBuffer;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.core.SectionPos;

import static java.lang.foreign.ValueLayout.JAVA_INT;

public final class NeighborhoodProbe {
    private static final Minecraft CLIENT = Minecraft.getInstance();
    private static final int X = -3, Y = -2, Z = -7;

    private static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    private static void fail() { throw new AssertionError("Unexpected publication"); }

    private static void rejects(Class<? extends RuntimeException> type, Runnable action) {
        try {
            action.run();
        } catch (RuntimeException ex) {
            if (type.isInstance(ex)) return;
            throw ex;
        }
        throw new AssertionError("Expected " + type);
    }

    private static Ticket capture(SectionNeighborhood reader) {
        return reader.capture(CLIENT, X, Y, Z, frame -> check(frame.isReadOnly()));
    }

    private static void stale(Ticket ticket) {
        check(!ticket.publishIfCurrent(NeighborhoodProbe::fail));
    }

    private static void publish(Ticket ticket) {
        int[] calls = {0};
        check(ticket.publishIfCurrent(() -> {
            stale(ticket);
            calls[0]++;
        }));
        check(calls[0] == 1);
        stale(ticket);
    }

    private static int status(int s, boolean sky) {
        if (!sky && s < 9) return 1;
        if (s % 9 == 8) return 0;
        return s == 12 ? 2 : 3;
    }

    private static void frame(MemorySegment segment, boolean sky) {
        check(segment.isReadOnly());
        var data = segment.asByteBuffer().order(JAVA_INT.order());
        check(data.getInt() == 0x52464e01 && data.getInt() == X && data.getInt() == Y
            && data.getInt() == Z && data.getInt() == (sky ? 1 : 0));
        for (int y = -2; y < 18; ++y) for (int z = -2; z < 18; ++z) for (int x = -2; x < 18; ++x) {
            int s = 13 + (x >> 4) + 3 * (z >> 4) + 9 * (y >> 4);
            int local = (x & 15) + 16 * (z & 15) + 256 * (y & 15);
            int id = switch (status(s, sky)) {
                case 3 -> 1 + s * 4096 + local;
                case 2 -> 0;
                default -> -1;
            };
            check(data.getInt() == id);
        }
        for (int s = 0; s < 27; ++s) {
            int kind = status(s, sky);
            check(data.getInt() == kind);
            if (kind >= 2) {
                int base = kind == 2 ? 0 : 1 + s * 4096;
                for (int q = 0; q < 64; ++q) check(data.getInt() == 64 * base + q);
            }
            for (int plane = 0; plane < 2; ++plane) {
                if (s == 11 || (plane == 1 && !sky)) check(data.getInt() == -1);
                else if (s != 13) check(data.getInt() == ((s + plane * 5) & 15));
                else {
                    check(data.getInt() == 16);
                    for (int i = 0; i < 2047; ++i) check(data.get() == (plane == 0 ? 0x41 : 0x23));
                    check(Byte.toUnsignedInt(data.get()) == (plane == 0 ? 0x89 : 0x67));
                }
            }
        }
        check(!data.hasRemaining());
    }

    private static void borrow(SectionNeighborhood reader, boolean abort) {
        var borrowed = new MemorySegment[1];
        var view = new ByteBuffer[1];
        var failure = new IllegalArgumentException("consumer");
        Consumer<MemorySegment> receiver = segment -> {
            borrowed[0] = segment;
            view[0] = segment.asByteBuffer();
            rejects(IllegalStateException.class, () -> capture(reader));
            rejects(IllegalStateException.class, reader::close);
            if (abort) throw failure;
        };
        try {
            publish(reader.capture(CLIENT, X, Y, Z, receiver));
            check(!abort);
        } catch (IllegalArgumentException ex) {
            check(abort && ex == failure);
        }
        check(!borrowed[0].scope().isAlive());
        rejects(IllegalStateException.class, () -> borrowed[0].get(JAVA_INT, 0));
        rejects(IllegalStateException.class, () -> view[0].get(0));
        publish(capture(reader));
    }

    private static void worker(SectionNeighborhood reader, ClientLevel level) throws Exception {
        int[][] copy = new int[1][];
        Ticket old = reader.capture(CLIENT, X, Y, Z, frame -> copy[0] = frame.toArray(JAVA_INT));
        var started = new CompletableFuture<Void>();
        var resume = new CompletableFuture<Void>();
        var task = CompletableFuture.runAsync(() -> {
            started.complete(null);
            rejects(IllegalStateException.class, () -> old.publishIfCurrent(NeighborhoodProbe::fail));
            resume.orTimeout(10, TimeUnit.SECONDS).join();
            check(copy[0][1] == X && copy[0][5] != -1);
        });
        try {
            started.get(10, TimeUnit.SECONDS);
            SectionNeighborhood.invalidate(level, X - 1, Y - 1, Z - 1);
            var fresh = capture(reader);
            publish(fresh);
        } finally {
            resume.complete(null);
        }
        task.get(10, TimeUnit.SECONDS);
        stale(old);
    }

    private static void lifecycle(SectionNeighborhood reader) {
        var cancelled = capture(reader);
        var peer = capture(reader);
        cancelled.close();
        cancelled.close();
        stale(cancelled);
        publish(peer);

        var throwing = capture(reader);
        rejects(IllegalArgumentException.class, () -> throwing.publishIfCurrent(() -> {
            throw new IllegalArgumentException("publication");
        }));
        stale(throwing);
        try (var inner = new SectionNeighborhood()) {
            var invalidated = reader.capture(CLIENT, X, Y, Z, frame -> {
                publish(capture(inner));
                SectionNeighborhood.invalidate(CLIENT.level, X, Y, Z);
            });
            stale(invalidated);
        }
        publish(capture(reader));
    }

    private static void invalidation(SectionNeighborhood reader, ClientLevel level) throws Exception {
        var chunks = level.getChunkSource();
        var other = new ClientLevel(false);
        var valid = capture(reader);
        SectionNeighborhood.invalidate(level, X + 2, Y, Z);
        SectionNeighborhood.invalidateBiomes(other.getChunkSource(), X, Z);
        publish(valid);

        level.beforeRead = () -> {
            level.beforeRead = () -> {};
            SectionNeighborhood.invalidate(level, X + 1, Y + 1, Z + 1);
        };
        check(reader.capture(CLIENT, X, Y, Z, frame -> fail()) == null);
        var old = capture(reader);
        var peer = capture(reader);
        SectionNeighborhood.invalidateLight(chunks, SectionPos.of(X, Y, Z));
        stale(old);
        stale(peer);
        old = capture(reader);
        SectionNeighborhood.invalidateBiomes(chunks, X + 1, Z);
        stale(old);

        worker(reader, level);
        old = capture(reader);
        CompletableFuture.runAsync(() -> SectionNeighborhood.invalidateBiomes(chunks, X, Z))
            .get(10, TimeUnit.SECONDS);
        stale(old);
        old = capture(reader);
        SectionNeighborhood.reset();
        stale(old);
        old = capture(reader);
        var returning = capture(reader);
        CLIENT.level = other;
        stale(old);
        publish(reader.capture(CLIENT, X, Y, Z, view -> frame(view, false)));
        CLIENT.level = level;
        stale(returning);
    }

    public static void main(String[] args) throws Exception {
        try (var reader = new SectionNeighborhood()) {
            check(capture(reader) == null);
            CLIENT.level = new ClientLevel(true);
            rejects(IllegalArgumentException.class, () -> reader.capture(CLIENT, -(1 << 21), Y, Z, f -> fail()));
            rejects(IllegalArgumentException.class, () -> reader.capture(CLIENT, X, 1, Z, f -> fail()));
            publish(reader.capture(CLIENT, X, Y, Z, view -> frame(view, true)));
            borrow(reader, false);
            borrow(reader, true);
            lifecycle(reader);
            invalidation(reader, CLIENT.level);
        }
    }
}
