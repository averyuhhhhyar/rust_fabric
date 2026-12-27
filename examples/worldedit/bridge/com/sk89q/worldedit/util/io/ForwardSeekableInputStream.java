// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io;

import java.io.IOException;
import java.io.InputStream;

/** Forward-only positioning over caller-provided Java streams. */
public class ForwardSeekableInputStream extends InputStream {
    protected InputStream parent;
    protected long position;

    public ForwardSeekableInputStream(InputStream parent) { this.parent = parent; }

    @Override
    public int read() throws IOException {
        int next = parent.read();
        position++;
        return next;
    }

    // The public adapter preserves the original stream's EOF accounting and
    // forwards mark and reset without restoring a separate position bookmark.
    @Override
    public int read(byte[] bytes, int offset, int length) throws IOException {
        int count = parent.read(bytes, offset, length);
        position += count;
        return count;
    }

    @Override
    public int read(byte[] bytes) throws IOException {
        int count = parent.read(bytes);
        position += count;
        return count;
    }

    @Override
    public long skip(long bytes) throws IOException {
        long count = parent.skip(bytes);
        position += count;
        return count;
    }

    public void seek(long target) throws IOException {
        long distance = target - position;
        if (distance < 0) throw new IOException("Can't seek backwards");
        if (distance > 0 && skip(distance) < distance) {
            throw new IOException("Failed to seek " + distance + " bytes");
        }
    }

    @Override
    public int available() throws IOException { return parent.available(); }

    @Override
    public synchronized void mark(int limit) { parent.mark(limit); }

    @Override
    public boolean markSupported() { return parent.markSupported(); }

    @Override
    public synchronized void reset() throws IOException { parent.reset(); }

    @Override
    public void close() throws IOException { parent.close(); }
}
