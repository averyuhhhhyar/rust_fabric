// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.extent.clipboard.io.sponge.ReaderUtil;
import com.sk89q.worldedit.internal.Constants;
import java.io.Closeable;
import java.io.DataInputStream;
import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.OptionalInt;
import java.util.zip.GZIPInputStream;
import org.enginehub.linbus.stream.LinStream;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinRootEntry;
import org.enginehub.linbus.tree.LinTagType;

/** The caller owns the source. Only a gzip inflater allocated here is ours to close. */
public final class SchematicInput implements LinStream, Closeable {
    private final DataInputStream input;

    public SchematicInput(InputStream source) throws IOException {
        var borrowed = new FilterInputStream(source) {
            @Override public void close() {}
        };
        input = new DataInputStream(new GZIPInputStream(borrowed));
    }

    @Override public LinRootEntry readRoot() throws IOException { return NativeNbt.readRoot(input); }
    @Override public void close() throws IOException { input.close(); }

    public static void release(LinStream source) throws IOException {
        if (source instanceof SchematicInput reader) reader.close();
    }

    public static boolean matches(InputStream input, int format) {
        try (var source = new SchematicInput(input)) {
            var root = source.readRoot();
            var tag = root.value();
            if (format == 3) {
                tag = tag.findTag("Schematic", LinTagType.compoundTag());
                if (tag == null) return false;
            } else if (!root.name().equals("Schematic")) {
                return false;
            }
            if (format == 0) return tag.value().containsKey("Materials");
            var value = tag.findTag("Version", LinTagType.intTag());
            return value != null && value.value() == format;
        } catch (Exception invalid) {
            return false;
        }
    }

    public static LinCompoundTag read(LinStream input, int format) throws IOException {
        var root = input.readRoot().value();
        var tag = format == 3 ? root.getTag("Schematic", LinTagType.compoundTag()) : root;
        int actual = ReaderUtil.getSchematicVersion(tag);
        if (actual != format) {
            throw new IllegalStateException("Schematic is not version " + format + ", but " + actual);
        }
        return tag;
    }

    public static OptionalInt version(LinStream input, int format) {
        try {
            var tag = read(input, format);
            if (format == 1) return OptionalInt.of(Constants.DATA_VERSION_MC_1_13_2);
            int version = tag.getTag("DataVersion", LinTagType.intTag()).value();
            return version < 0 ? OptionalInt.empty() : OptionalInt.of(version);
        } catch (IOException invalid) {
            return OptionalInt.empty();
        }
    }
}
