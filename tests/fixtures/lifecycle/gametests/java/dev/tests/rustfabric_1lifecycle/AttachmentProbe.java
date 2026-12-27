package dev.tests.rustfabric_1lifecycle;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.atomic.AtomicInteger;
import net.fabricmc.fabric.api.attachment.v1.AttachmentTarget;
import net.fabricmc.fabric.api.attachment.v1.AttachmentType;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerPlayer;

public final class AttachmentProbe {
    private static final AtomicInteger closed = new AtomicInteger();

    private AttachmentProbe() {}

    public static void session(int count) {
        if (count == 1) {
            // No server, world or player is captured by the shutdown probe.
            ServerLifecycleEvents.SERVER_STOPPED.register(server -> {
                if (!ContentAttachments.open(server)) closed.incrementAndGet();
            });
        } else if (closed.get() != 1) {
            throw new AssertionError("Previous server remained open to attachment observers");
        }
    }

    @SuppressWarnings("unchecked")
    private static <T> AttachmentType<T> type(String key) {
        return (AttachmentType<T>) ContentAttachments.type(
            Identifier.fromNamespaceAndPath("rustfabric_lifecycle", key));
    }

    public static void changes(ServerPlayer old, ServerPlayer replacement) {
        // Attempt to disable visits off the owning thread. No native listener
        // is invoked by this rejected registration.
        int result = CompletableFuture.supplyAsync(() -> ContentAttachments.watch(old, 0, false)).join();
        if (result != -1) throw new AssertionError("Wrong-thread attachment registration accepted");
        var visits = AttachmentProbe.<Integer>type("visits");
        var flag = AttachmentProbe.<Boolean>type("flag");
        var first = (AttachmentTarget) old;
        var other = (AttachmentTarget) replacement;
        first.setAttached(visits, 81);
        first.setAttached(visits, Integer.MIN_VALUE);
        first.setAttached(flag, true);
        first.setAttached(flag, false);
        other.setAttached(visits, 81);
        other.removeAttached(visits);
    }
}
