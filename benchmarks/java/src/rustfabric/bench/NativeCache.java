package rustfabric.bench;

import dev.rustfabric.usage.CacheChecks;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Comparator;

/** Compare the real generated cache path with trusted, fixed test resources. */
public final class NativeCache {
    private static Meter.Variant variant(String name, CacheChecks.Extractor extract, Path expected, boolean cold) {
        return new Meter.Variant(name, n -> {
            long checksum = 0;
            for (int i = 0; i < n; ++i) {
                if (cold) Files.delete(expected);
                var actual = extract.run();
                if (!expected.equals(actual)) throw new AssertionError("Different publication path");
                checksum += actual.hashCode();
            }
            return checksum;
        });
    }

    private static void compare(Path directory) throws Throwable {
        var before = directory.resolve("before.jar");
        var after = directory.resolve("after.jar");
        var resource = CacheChecks.resource(before);
        if (!resource.equals(CacheChecks.resource(after))) throw new AssertionError("Different native inputs");
        try (var oldLoader = CacheChecks.open(before); var newLoader = CacheChecks.open(after)) {
            var old = CacheChecks.extractor(oldLoader, resource);
            var current = CacheChecks.extractor(newLoader, resource);
            var file = old.run();
            if (!file.equals(current.run())) throw new AssertionError("Different native cache paths");
            for (boolean cold : new boolean[] {false, true}) {
                Meter.compare("native-cache/" + (cold ? "miss" : "hit") + "/" + resource.size(), 1,
                    variant("before", old, file, cold), variant("after", current, file, cold));
                if (!CacheChecks.hash(Files.newInputStream(file)).equals(resource.digest()))
                    throw new AssertionError("Cached bytes changed");
            }
        }
    }

    public static void main(String[] args) throws Throwable {
        if (args.length < 1) throw new IllegalArgumentException("Supply one or more paired fixture directories");
        var root = Files.createTempDirectory("fabric-cache-bench-");
        try {
            System.setProperty("rustfabric.cache", root.toString());
            for (String arg : args) compare(Path.of(arg));
        } finally {
            try (var paths = Files.walk(root)) {
                for (var path : paths.sorted(Comparator.reverseOrder()).toList()) Files.delete(path);
            }
        }
    }
}
