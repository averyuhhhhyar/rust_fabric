package dev.rustfabric.worldedit;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.ClosedWatchServiceException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardWatchEventKinds;
import java.nio.file.WatchService;
import java.util.concurrent.TimeUnit;

/** Cancel only this disposable test JVM, even when a shared Gradle daemon launched it. */
final class GameWatch {
    private GameWatch() {}

    static void start(Path directory) throws IOException {
        var root = directory.toRealPath();
        if (directory.getFileName().toString().startsWith(".rf-watch-owner-")
                && !directory.toAbsolutePath().equals(root)) {
            throw new IOException("Expected the original game owner directory");
        }
        if (!Path.of("").toRealPath().equals(root.getParent())
                || !root.getFileName().toString().startsWith(".rf-watch-")) {
            throw new IllegalArgumentException("Expected a private watch directory inside this game");
        }
        var marker = root.resolve("cancel");
        ensureActive(marker);
        boolean managed = GameLifetime.start(root);
        var watcher = root.getFileSystem().newWatchService();
        try {
            root.register(watcher, StandardWatchEventKinds.ENTRY_CREATE);
            // Close the race between testing the marker and registering the directory.
            ensureActive(marker);
            if (managed && !GameLifetime.active()) throw new IOException("Lost owner during watch setup");
            Runtime.getRuntime().addShutdownHook(Thread.ofPlatform().unstarted(() -> close(watcher)));
            Thread.ofPlatform().name("WorldEdit test guard").daemon().start(() -> watch(watcher, marker, managed));
            Files.createFile(root.resolve("ready"));
        } catch (IOException | RuntimeException error) {
            watcher.close();
            throw error;
        }
    }

    private static void ensureActive(Path marker) throws IOException {
        if (!Files.notExists(marker)) throw new IOException("Cancelled WorldEdit test launch");
    }

    private static void close(WatchService watcher) {
        try {
            watcher.close();
        } catch (IOException error) {
            throw new UncheckedIOException(error);
        }
    }

    private static void watch(WatchService watcher, Path marker, boolean managed) {
        try {
            while (true) {
                if (managed && !GameLifetime.active()) break;
                var key = managed ? watcher.poll(1, TimeUnit.SECONDS) : watcher.take();
                if (key == null) continue;
                key.pollEvents();
                // Recheck the actual file even on an OVERFLOW event. A vanished
                // watch directory means that the owner has already abandoned it.
                if (!key.reset()) {
                    if (!managed && Files.isDirectory(marker.getParent())) return;
                    break;
                }
                if (!Files.notExists(marker)) break;
            }
        } catch (ClosedWatchServiceException normalShutdown) {
            return;
        } catch (IOException lostOwner) {
            // Continue to bounded shutdown of this disposable game.
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
        }
        // Let Minecraft's ordinary shutdown hooks run. If a stuck server thread
        // prevents them from completing, stop only this disposable JVM.
        Thread.ofPlatform().name("WorldEdit test shutdown limit").daemon().start(() -> {
            try {
                Thread.sleep(5000);
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
            }
            Runtime.getRuntime().halt(124);
        });
        System.exit(124);
    }
}
