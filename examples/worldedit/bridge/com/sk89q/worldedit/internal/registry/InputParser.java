// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.registry;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import java.util.stream.Stream;

/** A typed parser with optional completion support. */
public abstract class InputParser<E> {
    protected final WorldEdit worldEdit;

    protected InputParser(WorldEdit worldEdit) { this.worldEdit = worldEdit; }

    /** Older providers override this method without handling a context. */
    @Deprecated(forRemoval = true)
    public Stream<String> getSuggestions(String input) { return Stream.empty(); }

    public Stream<String> getSuggestions(String input, ParserContext context) {
        return getSuggestions(input);
    }


    /** Return null only when another registered parser may try the same input. */
    public abstract E parseFromInput(String input, ParserContext context) throws InputParseException;
}
