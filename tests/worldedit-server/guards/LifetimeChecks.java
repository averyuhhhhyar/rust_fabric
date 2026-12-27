package dev.rustfabric.worldedit;

import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/** One controlled helper in an isolated JVM. Never launches a game. */
public final class LifetimeChecks {
    private LifetimeChecks() {}

    public static void claim(Path watch) throws IOException {
        if (!GameLifetime.start(watch)) throw new AssertionError("Did not require a lifetime");
    }

    private static String secondLoader(Path watch) throws Exception {
        var alias = Files.createTempDirectory(watch.getParent(), ".rf-watch-owner-");
        Files.copy(watch.resolve("owner"), alias.resolve("owner"));
        var source = LifetimeChecks.class.getProtectionDomain().getCodeSource().getLocation();
        try (var loader = new URLClassLoader(new URL[]{source}, ClassLoader.getPlatformClassLoader())) {
            var peer = Class.forName(LifetimeChecks.class.getName(), true, loader);
            if (peer == LifetimeChecks.class) throw new AssertionError("Expected an independent class loader");
            try {
                peer.getMethod("claim", Path.class).invoke(null, alias);
                throw new AssertionError("Another loader acquired the same game lifetime");
            } catch (InvocationTargetException denied) {
                return denied.getCause().getClass().getSimpleName();
            }
        }
    }

    public static void main(String[] args) throws Exception {
        var mode = args[0];
        var directory = Path.of(args[1]);
        if (mode.equals("reject")) {
            try {
                GameWatch.start(directory);
                throw new AssertionError("Accepted invalid handoff");
            } catch (IOException expected) {
                if (Files.exists(directory.resolve("ready"))) throw new AssertionError("Unexpected ready");
                System.out.println("rejected " + expected.getClass().getSimpleName());
                return;
            }
        }
        GameWatch.start(directory);
        if (mode.equals("ordinary")) {
            if (GameLifetime.active() || !Files.exists(directory.resolve("ready"))) {
                throw new AssertionError("Wrong ordinary guard configuration");
            }
            System.out.println("ordinary");
            return;
        }
        if (!GameLifetime.active()) throw new AssertionError("Missing scheduler");
        try {
            GameLifetime.start(directory);
            throw new AssertionError("Accepted second handoff");
        } catch (IOException expected) {
            if (!GameLifetime.active()) throw new AssertionError("Dropped lock on reentry");
        }
        if (!Files.isRegularFile(directory.resolve("claimed")) || !Files.isRegularFile(directory.resolve("ready"))) {
            throw new AssertionError("Guard did not arm");
        }
        System.out.println("armed");
        if (mode.equals("clean")) return;
        if (mode.equals("duplicate")) {
            var result = secondLoader(directory);
            System.out.println("duplicate " + result);
            Files.createFile(directory.resolve("probed"));
            // A separate process now probes the actual byte lock.
            if (System.in.read() != 'x' || !result.equals("IOException") || !GameLifetime.active()) {
                throw new AssertionError("Unsafe duplicate loader");
            }
            return;
        }
        if (!mode.equals("lost")) throw new IllegalArgumentException(mode);
        if (!new CountDownLatch(1).await(6, TimeUnit.SECONDS)) throw new AssertionError("Owner death not detected");
    }
}
