package dev.rustfabric.worldedit;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Supplier;

/** Selection packets require live registry and player reads on the fixture's server thread. */
final class UpdateCapture<T> {
    private final Thread owner = Thread.currentThread();
    private final List<T> packets = new ArrayList<>();
    private volatile boolean wrongThread;

    void record(Supplier<T> snapshot) {
        if (Thread.currentThread() != owner) {
            wrongThread = true;
            return;
        }
        T packet = snapshot.get();
        if (packet != null) packets.add(packet);
    }

    List<T> collect() {
        if (wrongThread || Thread.currentThread() != owner) {
            throw new IllegalStateException("Selection packet capture left the server thread");
        }
        return List.copyOf(packets);
    }
}
