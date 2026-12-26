// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io.file;

import com.google.common.collect.ImmutableList;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.FileTime;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.Spliterator;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;

/**
 * Preserve the caller's path provider and object identity. A path inside an
 * archive cannot be reopened by its display text on the native filesystem.
 */
public class MorePaths {
    private static final FileTime EPOCH = FileTime.fromMillis(0);

    private MorePaths() {}

    private static FileTime modified(Path path) {
        try {
            return Files.getLastModifiedTime(path);
        } catch (IOException ignored) {
            return EPOCH;
        }
    }

    public static Comparator<Path> oldestFirst() {
        return Comparator.comparing(MorePaths::modified);
    }

    public static Comparator<Path> newestFirst() {
        return oldestFirst().reversed();
    }

    public static Stream<Path> iterPaths(Path path) {
        var parents = new ArrayList<Path>(path.getNameCount() + 1);
        for (var current = path; current != null; current = current.getParent()) {
            parents.add(current);
        }
        return ImmutableList.copyOf(parents.reversed()).stream();
    }

    public static Spliterator<Path> optimizedSpliterator(Path path) {
        var names = StreamSupport.stream(path.spliterator(), false).toArray(Path[]::new);
        return Arrays.spliterator(names);
    }
}
