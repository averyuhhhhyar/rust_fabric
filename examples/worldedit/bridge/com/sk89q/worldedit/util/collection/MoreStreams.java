// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.collection;

import com.google.common.collect.AbstractIterator;
import java.nio.ByteBuffer;
import java.nio.IntBuffer;
import java.nio.LongBuffer;
import java.util.Iterator;
import java.util.Spliterator;
import java.util.Spliterators;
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
        var input = stream.spliterator();
        var prefix = new AbstractIterator<T>() {
            private Iterator<T> remaining = Spliterators.iterator(input);

            @Override protected T computeNext() {
                if (remaining.hasNext()) {
                    T value = remaining.next();
                    if (!predicate.test(value)) return value;
                }
                remaining = null;
                return endOfData();
            }
        };
        // Preserve WorldEdit's estimated-size overload. For non-concurrent
        // sources the JDK reintroduces SIZED, observable in count() and toList().
        int flags = input.characteristics() & ~(Spliterator.SIZED | Spliterator.SUBSIZED);
        var result = Spliterators.spliterator(prefix, input.estimateSize(), flags);
        return StreamSupport.stream(result, stream.isParallel()).onClose(stream::close);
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
