// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.registry;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import java.util.List;
import java.util.Locale;
import java.util.stream.Stream;

public abstract class SimpleInputParser<E> extends InputParser<E> {
    protected SimpleInputParser(WorldEdit worldEdit) { super(worldEdit); }

    public abstract List<String> getMatchedAliases();
    public abstract E parseFromSimpleInput(String input, ParserContext context) throws InputParseException;
    public String getPrimaryMatcher() { return getMatchedAliases().getFirst(); }

    @Override
    public E parseFromInput(String input, ParserContext context) throws InputParseException {
        return getMatchedAliases().contains(input) ? parseFromSimpleInput(input, context) : null;
    }

    @Override
    public Stream<String> getSuggestions(String input, ParserContext context) {
        if (input.isEmpty()) return Stream.of(getPrimaryMatcher());
        String term = input.toLowerCase(Locale.ROOT);
        return getMatchedAliases().stream().filter(alias -> alias.startsWith(term)).limit(1);
    }
}
