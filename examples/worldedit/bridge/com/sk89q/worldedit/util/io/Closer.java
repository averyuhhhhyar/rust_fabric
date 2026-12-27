// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io;

import java.io.Closeable;
import java.io.IOException;
import java.util.ArrayDeque;
import java.util.zip.ZipFile;

/** Close dependent streams before their owning ZIP files, preserving the primary failure. */
public final class Closer implements Closeable {
    private final ArrayDeque<Closeable> streams = new ArrayDeque<>();
    private final ArrayDeque<ZipFile> archives = new ArrayDeque<>();
    private Throwable primary;

    private Closer() {}

    public static Closer create() { return new Closer(); }

    public <C extends Closeable> C register(C stream) {
        streams.push(stream);
        return stream;
    }

    public <Z extends ZipFile> Z register(Z archive) {
        archives.push(archive);
        return archive;
    }

    public RuntimeException rethrowAndClose(Throwable cause) throws IOException {
        try {
            throw rethrow(cause);
        } finally {
            close();
        }
    }

    public RuntimeException rethrow(Throwable cause) throws IOException {
        return rethrow(cause, RuntimeException.class);
    }

    public <X extends Exception> RuntimeException rethrow(Throwable cause, Class<X> type) throws IOException, X {
        return rethrow(cause, type, RuntimeException.class);
    }

    public <X extends Exception, Y extends Exception> RuntimeException rethrow(
            Throwable cause, Class<X> first, Class<Y> second) throws IOException, X, Y {
        primary = cause;
        if (cause instanceof IOException io) throw io;
        if (first.isInstance(cause)) throw first.cast(cause);
        if (second.isInstance(cause)) throw second.cast(cause);
        if (cause instanceof RuntimeException runtime) throw runtime;
        if (cause instanceof Error error) throw error;
        throw new RuntimeException(cause);
    }

    @Override
    public void close() throws IOException {
        Throwable failure = primary;
        while (!streams.isEmpty() || !archives.isEmpty()) {
            try {
                (streams.isEmpty() ? archives.pop() : streams.pop()).close();
            } catch (Throwable cause) {
                if (failure == null) failure = cause;
                else if (failure != cause) failure.addSuppressed(cause);
            }
        }
        if (primary == null && failure != null) {
            if (failure instanceof IOException io) throw io;
            throw new AssertionError(failure);
        }
    }
}
