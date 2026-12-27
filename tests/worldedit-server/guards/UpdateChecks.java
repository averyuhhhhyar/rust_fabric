package dev.rustfabric.worldedit;

import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;

/** A packet callback on another thread must never evaluate its live game reads. */
public final class UpdateChecks {
    private UpdateChecks() {}

    public static void main(String[] args) throws InterruptedException {
        var capture = new UpdateCapture<String>();
        capture.record(() -> "clear");
        capture.record(() -> null); // Unrelated custom payload.
        capture.record(() -> "marker");
        if (!capture.collect().equals(List.of("clear", "marker"))) throw new AssertionError("reordered updates");
        var read = new AtomicBoolean();
        Thread.ofPlatform().start(() -> capture.record(() -> {
            read.set(true);
            return "wrong player";
        })).join();
        if (read.get()) throw new AssertionError("off-thread game read");
        try {
            capture.collect();
            throw new AssertionError("invalid capture accepted");
        } catch (IllegalStateException expected) {
            if (!expected.getMessage().contains("server thread")) throw expected;
        }
    }
}
