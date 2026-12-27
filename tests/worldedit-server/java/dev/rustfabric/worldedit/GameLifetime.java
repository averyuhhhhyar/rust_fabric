package dev.rustfabric.worldedit;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.Map;

/** Optional test-only guard for Java children launched through a Gradle daemon. */
final class GameLifetime {
    private GameLifetime() {}

    // Retain this particular channel through JVM exit, including blocked shutdown hooks.
    // Closing another descriptor on the inode can invalidate process-scoped locks.
    private static FileLock game;

    static synchronized boolean start(Path watch) throws IOException {
        if (game != null) throw new IOException("Game already has a lifetime lock");
        if (!watch.getFileName().toString().startsWith(".rf-watch-owner-")) return false;
        // A second class loader has its own static fields. Reject it before
        // opening any channel, since even a failed second lock attempt could
        // release the first lock on close. This JVM serves only one test.
        if (System.getProperties().putIfAbsent("rustfabric.tests.lifetime.claimed", "true") != null) {
            throw new IOException("A game already claimed this JVM");
        }
        // Consume the private handoff exactly once, even for failed launches.
        Files.createFile(watch.resolve("claimed"));
        var ticket = watch.resolve("owner");
        var uid = Files.getAttribute(watch, "unix:uid", LinkOption.NOFOLLOW_LINKS);
        check(ticket, uid, 0100600);
        byte[] raw;
        try (var input = Files.newInputStream(ticket, LinkOption.NOFOLLOW_LINKS)) {
            raw = input.readNBytes(4097);
        }
        if (raw.length == 0 || raw.length > 4096) throw new IOException("Invalid game owner path length");
        var path = Path.of(StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(raw)).toString());
        if (!path.isAbsolute() || !path.equals(path.toRealPath())
                || !path.getFileName().toString().matches("[1-9][0-9]*-[1-9][0-9]*-[a-f0-9]{24}\\.lease")
                || !path.getParent().endsWith("game-life")) {
            throw new IOException("Invalid game owner path");
        }
        check(path.getParent(), uid, 0040700);
        var before = check(path, uid, 0100600);
        if (Files.size(path) != 0) throw new IOException("Unexpected game owner contents");
        var channel = FileChannel.open(path, StandardOpenOption.WRITE, LinkOption.NOFOLLOW_LINKS);
        try {
            var lock = channel.tryLock(1, 1, false);
            if (lock == null || !before.equals(check(path, uid, 0100600)) || !active(channel)) {
                throw new IOException("Unavailable game owner");
            }
            game = lock;
            return true;
        } catch (IOException | RuntimeException failure) {
            channel.close();
            throw failure;
        }
    }

    // TODO: Windows and macOS need native identity checks and independent tests for
    // cross-process range locking. Only the Linux scheduler provides these markers.
    private static Map<String, Object> check(Path path, Object uid, int mode) throws IOException {
        var attrs = Files.readAttributes(path, "unix:uid,dev,ino,mode,nlink", LinkOption.NOFOLLOW_LINKS);
        if (!uid.equals(attrs.get("uid")) || !Integer.valueOf(mode).equals(attrs.get("mode"))
                || (mode == 0100600 && ((Number) attrs.get("nlink")).longValue() != 1)) {
            throw new IOException("Untrusted game owner marker");
        }
        return attrs;
    }

    static synchronized boolean active() throws IOException {
        return game != null && game.isValid() && active(game.channel());
    }

    private static boolean active(FileChannel channel) throws IOException {
        // The scheduler owns byte zero. A second claimant can never become the owner
        // because the launcher creates a unique file and never reuses its pathname.
        try (var abandoned = channel.tryLock(0, 1, false)) {
            return abandoned == null;
        }
    }
}
