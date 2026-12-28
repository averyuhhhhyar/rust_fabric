package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.util.io.file.AttributeTarget;
import com.sk89q.worldedit.util.io.file.MorePaths;
import com.sk89q.worldedit.util.io.file.SafeFiles;
import java.io.IOException;
import java.net.URI;
import java.nio.file.ClosedFileSystemException;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.FileTime;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Map;
import java.util.Spliterator;

/** Exercise host providers directly, without consulting the native filesystem from Rust. */
public final class PathChecks {
    private PathChecks() {}

    private static void check(Path path) {
        var parents = new ArrayList<Path>();
        for (Path p = path; p != null; p = p.getParent()) parents.add(p);
        Collections.reverse(parents);
        var traversal = MorePaths.iterPaths(path).spliterator();
        int required = Spliterator.ORDERED | Spliterator.SIZED | Spliterator.SUBSIZED
            | Spliterator.IMMUTABLE | Spliterator.NONNULL;
        assert traversal.hasCharacteristics(required) : traversal.characteristics();
        assert traversal.getExactSizeIfKnown() == parents.size();
        var actual = new ArrayList<Path>();
        var prefix = traversal.trySplit();
        if (prefix != null) prefix.forEachRemaining(actual::add);
        traversal.forEachRemaining(actual::add);
        assert parents.equals(actual) : actual;
        assert actual.getLast() == path;
        for (var p : actual) assert p.getFileSystem() == path.getFileSystem();

        var names = new ArrayList<Path>();
        path.forEach(names::add);
        var split = MorePaths.optimizedSpliterator(path);
        assert split.hasCharacteristics(Spliterator.ORDERED | Spliterator.SIZED | Spliterator.SUBSIZED);
        var result = new ArrayList<Path>();
        var left = split.trySplit();
        if (left != null) left.forEachRemaining(result::add);
        split.forEachRemaining(result::add);
        assert result.equals(names) : result;
        System.out.println("RF_RESULT path " + path + " " + actual + " " + result);
    }

    private static Path timestamp(Path parent, String name, long millis) throws Exception {
        var path = Files.createFile(parent.resolve(name));
        return Files.setLastModifiedTime(path, FileTime.fromMillis(millis));
    }

    private static void modified(Path parent) throws Exception {
        var old = timestamp(parent, "old.dat", 978307200000L);
        var recent = timestamp(parent, "recent.dat", 1735689600000L);
        var same = timestamp(parent, "same.dat", 1735689600000L);
        var missing = parent.resolve("absent.dat");
        var oldest = MorePaths.oldestFirst();
        var newest = MorePaths.newestFirst();
        assert oldest.compare(old, recent) < 0;
        assert newest.compare(old, recent) > 0;
        assert oldest.compare(recent, same) == 0;
        assert newest.compare(same, recent) == 0;
        assert oldest.compare(missing, old) < 0;
        assert newest.compare(missing, old) > 0;
        assert newest.compare(missing, parent.resolve("unreadable")) == 0;
        // Reuse the same comparators across live changes on both providers.
        Files.setLastModifiedTime(old, FileTime.fromMillis(1893456000000L));
        assert oldest.compare(old, recent) > 0;
        assert newest.compare(old, recent) < 0;
        Files.delete(same);
        assert oldest.compare(same, missing) == 0;
        assert newest.compare(same, recent) > 0;
        System.out.println("RF_RESULT timestamp equal, missing and ordered");
    }

    private static void safeFiles() throws Exception {
        var dirAttrs = SafeFiles.getOwnerOnlyFileAttributes(AttributeTarget.DIRECTORY);
        var fileAttrs = SafeFiles.getOwnerOnlyFileAttributes(AttributeTarget.FILE);
        var root = Files.createTempDirectory(Path.of("."), "owner-only-", dirAttrs);
        try {
            var child = Files.createDirectory(root.resolve("nested"), dirAttrs);
            var entry = Files.createFile(child.resolve("😺.dat"), fileAttrs);
            if (FileSystems.getDefault().supportedFileAttributeViews().contains("posix")) {
                assert Files.getPosixFilePermissions(child).equals(PosixFilePermissions.fromString("rwx------"));
                assert Files.getPosixFilePermissions(entry).equals(PosixFilePermissions.fromString("rw-------"));
            } else {
                assert dirAttrs.length == 0 && fileAttrs.length == 0;
            }
            try {
                SafeFiles.tryHardToDeleteDir(entry);
                throw new AssertionError("File accepted as directory");
            } catch (IOException expected) {
                assert Files.isRegularFile(entry);
            }
            try {
                SafeFiles.tryHardToDelete(child);
                throw new AssertionError("Nonempty directory removed");
            } catch (IOException expected) {
                assert expected.getCause() instanceof IOException && expected.getSuppressed().length == 1;
            }
            try (var snapshot = SafeFiles.noLeakFileList(child)) {
                SafeFiles.tryHardToDelete(entry);
                SafeFiles.tryHardToDelete(entry);
                assert snapshot.map(SafeFiles::canonicalFileName).toList().equals(java.util.List.of("😺.dat"));
            }
            Files.createFile(child.resolve("remaining"));
        } finally {
            SafeFiles.tryHardToDeleteDir(root);
        }
        assert Files.notExists(root);
        SafeFiles.tryHardToDeleteDir(root);
    }

    public static void main(String[] args) throws Exception {
        safeFiles();
        for (String path : new String[] {"", ".", "..", "a", "a/b", "a/./b/../c", "/", "/a/b"}) {
            check(Path.of(path));
        }
        if (System.getProperty("os.name").startsWith("Windows")) {
            // Lexical checks only. Never attempt to open a network resource.
            check(Path.of("\\\\server\\share\\folder\\file"));
            check(Path.of("C:\\folder\\file"));
            check(Path.of("C:relative\\file"));
        }
        modified(Path.of("."));
        var uri = URI.create("jar:" + Path.of("paths.zip").toUri());
        Path closed;
        try (var zip = FileSystems.newFileSystem(uri, Map.of("create", "true"))) {
            check(zip.getPath("/"));
            check(zip.getPath("relative/../path"));
            check(zip.getPath("/a/b/c"));
            modified(zip.getPath("/"));
            closed = zip.getPath("/old.dat");
        }
        try {
            MorePaths.oldestFirst().compare(closed, closed);
            throw new AssertionError("Expected failure from closed archive");
        } catch (ClosedFileSystemException expected) {
            System.out.println("RF_RESULT closed archive");
        }
    }
}
