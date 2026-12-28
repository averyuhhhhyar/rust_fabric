// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.collection;

import java.nio.ByteBuffer;
import java.nio.IntBuffer;
import java.nio.LongBuffer;
import java.util.function.Predicate;
import java.util.stream.IntStream;
import java.util.stream.LongStream;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;

public class MoreStreams {
    private MoreStreams() {}

    public static <T> Stream<T> takeWhile(Stream<T> stream, Predicate<T> predicate) {
        return takeUntil(stream, predicate.negate());
    }

    public static <T> Stream<T> takeUntil(Stream<T> stream, Predicate<T> predicate) {
        // Evaluate the stop condition in encounter order even for a parallel
        // consumer. A prefix cannot promise the original source's full size.
        boolean parallel = stream.isParallel();
        var prefix = StreamSupport.stream(stream.spliterator(), false).takeWhile(value -> !predicate.test(value));
        return StreamSupport.stream(prefix.spliterator(), parallel).onClose(stream::close);
    }

    // Absolute reads retain the original bounds and leave the caller's cursor alone.
    public static IntStream bufferStream(ByteBuffer buffer) {
        return IntStream.range(buffer.position(), buffer.limit()).map(buffer::get);
    }

    public static IntStream bufferStream(IntBuffer buffer) {
        return IntStream.range(buffer.position(), buffer.limit()).map(buffer::get);
    }

    public static LongStream bufferStream(LongBuffer buffer) {
        return IntStream.range(buffer.position(), buffer.limit()).mapToLong(buffer::get);
    }
}
