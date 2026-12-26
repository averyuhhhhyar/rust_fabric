package dev.rustfabric.usage;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.DigestInputStream;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.concurrent.Callable;
import java.util.concurrent.CyclicBarrier;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.jar.JarOutputStream;

/** Test only the extractor inside a generated usage-fixture JAR. Never load the synthetic bytes. */
public final class CacheChecks {
    private static final String BRIDGE = "dev.rustfabric.usage.NativeBridge";

    public record Resource(String name, String digest, long size) {}

    public static String hash(InputStream stream) throws Exception {
        var hash = MessageDigest.getInstance("SHA-256");
        try (var bytes = new DigestInputStream(stream, hash)) {
            bytes.transferTo(OutputStream.nullOutputStream());
        }
        return HexFormat.of().formatHex(hash.digest());
    }

    public static Resource resource(Path path) throws Exception {
        try (var jar = new JarFile(path.toFile())) {
            var entries = jar.stream().filter(entry -> entry.getName().startsWith("natives/")
                && !entry.isDirectory()).toList();
            if (entries.size() != 1) throw new AssertionError("Expected a host-only fixture");
            var entry = entries.getFirst();
            return new Resource("/" + entry.getName(), hash(jar.getInputStream(entry)), entry.getSize());
        }
    }

    public static URLClassLoader open(Path path) throws IOException {
        return new URLClassLoader(new URL[] {path.toUri().toURL()}, ClassLoader.getPlatformClassLoader());
    }

    @FunctionalInterface
    public interface Extractor {
        Path run() throws Exception;
    }

    public static Extractor extractor(ClassLoader loader, Resource resource) throws Throwable {
        var type = Class.forName(BRIDGE + "$Library", true, loader);
        if (type.getClassLoader() != loader) throw new AssertionError("Wrong extractor");
        var lookup = MethodHandles.privateLookupIn(type, MethodHandles.lookup());
        var ctor = lookup.findConstructor(type, MethodType.methodType(void.class, String.class, String.class));
        var instance = ctor.invoke(resource.name(), resource.digest());
        MethodHandle extract = lookup.findVirtual(type, "extract", MethodType.methodType(Path.class)).bindTo(instance);
        return () -> {
            try {
                return (Path) extract.invokeExact();
            } catch (Exception | Error failure) {
                throw failure;
            } catch (Throwable failure) {
                throw new AssertionError(failure);
            }
        };
    }

    private static void verify(Path cache, Path file, Resource resource) throws Exception {
        Path parent = cache.resolve("usage").resolve(resource.digest());
        if (!file.getParent().equals(parent) || Files.size(file) != resource.size()
                || !hash(Files.newInputStream(file)).equals(resource.digest()))
            throw new AssertionError("Invalid cache content");
        if (file.getFileSystem().supportedFileAttributeViews().contains("posix")) {
            String permissions = PosixFilePermissions.toString(Files.getPosixFilePermissions(parent));
            if (!permissions.endsWith("------")) throw new AssertionError("Shared cache permissions");
        }
    }

    private static Path race(Extractor extract) throws Exception {
        try (var pool = Executors.newFixedThreadPool(8)) {
            var gate = new CyclicBarrier(8);
            var calls = new ArrayList<Callable<Path>>();
            for (int i = 0; i < 8; ++i) {
                calls.add(() -> {
                    gate.await(10, TimeUnit.SECONDS);
                    return extract.run();
                });
            }
            var results = pool.invokeAll(calls, 30, TimeUnit.SECONDS);
            Path first = results.getFirst().get();
            for (var result : results) {
                if (!first.equals(result.get())) throw new AssertionError("Extractor used different paths");
            }
            return first;
        }
    }

    private static void reject(Extractor extract, String message) throws Exception {
        try {
            extract.run();
            throw new AssertionError("Unexpected success");
        } catch (IOException failure) {
            if (!failure.getMessage().contains(message)) throw failure;
        }
    }

    private static void large(Path original, Path synthetic, Path cache) throws Throwable {
        try (var input = new JarFile(original.toFile());
                var output = new JarOutputStream(Files.newOutputStream(synthetic))) {
            for (String suffix : new String[] {".class", "$Library.class"}) {
                String file = BRIDGE.replace('.', '/') + suffix;
                output.putNextEntry(new JarEntry(file));
                try (var stream = input.getInputStream(input.getJarEntry(file))) {
                    stream.transferTo(output);
                }
                output.closeEntry();
            }
            output.putNextEntry(new JarEntry("natives/test-payload.bin"));
            byte[] block = new byte[1 << 16];
            for (int i = 0; i < 1024; ++i) output.write(block);
            output.closeEntry();
        }
        try (var loader = open(synthetic)) {
            Resource big = resource(synthetic);
            if (big.size() <= Runtime.getRuntime().maxMemory())
                throw new AssertionError("Use a heap smaller than the test payload");
            Extractor extract = extractor(loader, big);
            verify(cache, extract.run(), big);
            verify(cache, extract.run(), big);
        }
    }

    public static void main(String[] args) throws Throwable {
        Path jar = Path.of(args[0]);
        Path scratch = Files.createDirectory(Path.of(args[1]).toAbsolutePath());
        Path cache = scratch.resolve("cache");
        System.setProperty("rustfabric.cache", cache.toString());
        try (var loader = open(jar)) {
            var file = resource(jar);
            var extract = extractor(loader, file);
            var path = race(extract);
            verify(cache, path, file);
            var modified = Files.getLastModifiedTime(path);
            if (!extract.run().equals(path) || !modified.equals(Files.getLastModifiedTime(path)))
                throw new AssertionError("Unexpected rewrite");
            Files.writeString(path, "corrupt");
            verify(cache, race(extract), file);
            if (path.getFileSystem().supportedFileAttributeViews().contains("posix")) {
                var original = scratch.resolve("original");
                Files.move(path, original);
                Files.createSymbolicLink(path, original);
                verify(cache, extract.run(), file);
                if (Files.isSymbolicLink(path) || !hash(Files.newInputStream(original)).equals(file.digest()))
                    throw new AssertionError("Reused a symbolic link or changed another file");
                var untrusted = Files.createDirectory(scratch.resolve("external"));
                var directory = path.getParent();
                var saved = Files.move(directory, scratch.resolve("saved"));
                Files.createSymbolicLink(directory, untrusted);
                try {
                    extract.run();
                    throw new AssertionError("Followed a cache directory link");
                } catch (IOException expected) {
                    try (var files = Files.list(untrusted)) {
                        if (files.findAny().isPresent()) throw new AssertionError("Unexpected redirected write");
                    }
                } finally {
                    Files.delete(directory);
                    Files.move(saved, directory);
                }
            }
            var wrong = "0".repeat(64);
            reject(extractor(loader, new Resource(file.name(), wrong, file.size())), "digest mismatch");
            reject(extractor(loader, new Resource("/missing.bin", wrong, 0)), "Missing native resource");
            try (var files = Files.walk(cache)) {
                if (files.filter(Files::isRegularFile).count() != 1)
                    throw new AssertionError("Unexpected partial or corrupt file");
            }
        }
        if (args.length == 3 && args[2].equals("large")) large(jar, scratch.resolve("large.jar"), cache);
    }
}
