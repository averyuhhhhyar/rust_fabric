package dev.rustfabric.worldedit;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.CountDownLatch;

/** Launched in a fresh, isolated JVM for each control. No game or Gradle daemon required. */
public final class WatchChecks {
    private WatchChecks() {}

    public static void main(String[] args) throws Exception {
        var mode = args[0];
        var directory = Path.of(args[1]);
        var marker = directory.resolve("cancel");
        if (mode.equals("early")) {
            Files.createFile(marker);
            try {
                GameWatch.start(directory);
                throw new AssertionError("Armed after cancellation");
            } catch (IOException expected) {
                if (!expected.getMessage().equals("Cancelled WorldEdit test launch")) throw expected;
                return;
            }
        }
        if (mode.equals("foreign")) {
            try {
                GameWatch.start(directory);
                throw new AssertionError("Accepted a different game's directory");
            } catch (IllegalArgumentException expected) {
                return;
            }
        }
        GameWatch.start(directory);
        if (mode.equals("normal")) return;

        Runtime.getRuntime().addShutdownHook(Thread.ofPlatform().unstarted(() -> {
            try {
                Files.createFile(directory.resolve("shutdown"));
                if (mode.equals("blocked")) new CountDownLatch(1).await();
            } catch (IOException error) {
                throw new UncheckedIOException(error);
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
            }
        }));
        Files.createFile(marker);
        new CountDownLatch(1).await();
    }
}
