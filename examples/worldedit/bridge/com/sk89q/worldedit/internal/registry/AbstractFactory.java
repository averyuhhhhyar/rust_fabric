// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.registry;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.ParserContext;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Objects;

/** Registered completion providers precede the factory's fallback in registration order. */
public abstract class AbstractFactory<E> {
    protected final WorldEdit worldEdit;
    private final List<InputParser<E>> parsers = new ArrayList<>();

    protected AbstractFactory(WorldEdit worldEdit, InputParser<E> fallback) {
        this.worldEdit = Objects.requireNonNull(worldEdit);
        parsers.add(Objects.requireNonNull(fallback));
    }

    public void register(InputParser<E> parser) {
        parsers.add(parsers.size() - 1, Objects.requireNonNull(parser));
    }

    public List<InputParser<E>> getParsers() { return Collections.unmodifiableList(parsers); }

    public List<String> getSuggestions(String input) {
        return getSuggestions(input, new ParserContext());
    }

    public List<String> getSuggestions(String input, ParserContext context) {
        var matches = new ArrayList<String>();
        for (var parser : parsers) {
            try (var stream = parser.getSuggestions(input, context)) {
                stream.sequential().forEachOrdered(matches::add);
            }
        }
        return matches;
    }
}
