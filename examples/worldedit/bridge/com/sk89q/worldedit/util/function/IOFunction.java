// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.function;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.util.function.Function;

@FunctionalInterface
public interface IOFunction<T, R> {
    R apply(T value) throws IOException;

    static <T, R> Function<T, R> unchecked(IOFunction<T, R> callback) {
        return value -> {
            try {
                return callback.apply(value);
            } catch (IOException cause) {
                throw new UncheckedIOException(cause);
            }
        };
    }
}
