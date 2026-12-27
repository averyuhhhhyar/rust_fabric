// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.registry;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.NoMatchException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Objects;

/** Registered parsers precede the factory's fallback in registration order. */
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


    public E parseFromInput(String input, ParserContext context) throws InputParseException {
        for (var parser : getParsers()) {
            E result = parser.parseFromInput(input, context);
            if (result != null) return result;
        }
        throw new NoMatchException(TranslatableComponent.of("worldedit.error.no-match", TextComponent.of(input)));
    }
}
