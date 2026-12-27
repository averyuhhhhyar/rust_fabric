// SPDX-License-Identifier: GPL-3.0-or-later
package org.enginehub.linbus.stream;

import dev.rustfabric.worldedit.NativeNbt;
import java.io.DataInput;
import java.io.IOException;
import org.enginehub.linbus.common.IOFunction;

/** Named compound reader used by WorldEdit snapshot import. The caller owns the input. */
public final class LinBinaryIO {
    private LinBinaryIO() {}

    public static <R> R readUsing(DataInput input, IOFunction<? super LinStream, R> reader) throws IOException {
        LinStream stream = () -> NativeNbt.readRoot(input);
        return reader.apply(stream);
    }
}
