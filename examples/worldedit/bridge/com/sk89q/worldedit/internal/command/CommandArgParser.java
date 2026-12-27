// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.command;

import com.google.common.collect.AbstractIterator;
import com.google.common.collect.Streams;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import dev.rustfabric.worldedit.ArgumentWindows;
import java.util.stream.Stream;

/** Read tokens in small batches, surfacing a lexical failure only when its record is requested. */
public class CommandArgParser extends AbstractIterator<ExtractedArg> {
    private final String input;
    private final boolean completions;
    private int cursor;
    private char[] window;
    private int base;
    private int[] records;
    private int offset;
    private int end;

    private CommandArgParser(String input, boolean completions) {
        this.input = input;
        this.completions = completions;
    }

    public static Stream<ExtractedArg> parse(String argString, boolean forCompletions) {
        return Streams.stream(new CommandArgParser(argString, forCompletions));
    }

    public static String escape(String arg) {
        return encode(arg, 0);
    }

    public static String quote(String arg, char quoteChar) {
        if (quoteChar != '\'' && quoteChar != '"') {
            throw new IllegalArgumentException("Not a quote character: " + quoteChar);
        }
        return encode(arg, quoteChar);
    }

    private static String encode(String arg, int delimiter) {
        char[] text = arg.toCharArray();
        char[] result = new char[(int) Math.min(2L * text.length + 2, Integer.MAX_VALUE - 8L)];
        int width = ArgumentWindows.encode(text, result, delimiter);
        if (width < 0 || width > result.length) throw new IllegalStateException("Invalid quoted length");
        return width == 0 ? arg : new String(result, 0, width);
    }

    @Override
    protected ExtractedArg computeNext() {
        if (cursor < 0) return endOfData();
        if (offset == end) refill();
        int boundary = records[offset++];
        int width = records[offset++];
        if (boundary < 0) throw failure(boundary, width);
        boolean unclosed = width < 0;
        if (unclosed) width = ~width;
        int start = cursor;
        int from = start - base;
        if (boundary < from || boundary > window.length || width > boundary - from) {
            throw new IllegalStateException("Invalid parser range");
        }
        int to = base + boundary;
        cursor = to == input.length() ? -1 : to + 1;
        return new ExtractedArg(new String(window, from, width), start, to, unclosed);
    }

    private void refill() {
        base = cursor;
        if (records == null) records = new int[2 * 64];
        int left = input.length() - base;
        int size = Math.min(left, 512);
        for (;;) {
            if (window == null || window.length != size) window = new char[size];
            input.getChars(base, base + size, window, 0);
            int count = ArgumentWindows.read(window, records, size == left, completions);
            if (count > 0 && count <= records.length / 2) {
                offset = 0;
                end = 2 * count;
                return;
            }
            if (count != 0 || size == left) throw new IllegalStateException("Invalid parser window");
            // A single token may exceed a window. Retry only its own prefix.
            size = (int) Math.min(left, 2L * size);
        }
    }

    private static CommandArgParseException failure(int code, int unit) {
        return new CommandArgParseException(switch (code) {
            case -1 -> TranslatableComponent.of("worldedit.command.parse-error.invalid-escape-at-end");
            case -2 -> TranslatableComponent.of("worldedit.command.parse-error.invalid-escaped-character",
                    TextComponent.of(String.valueOf((char) unit)));
            case -3 -> TranslatableComponent.of("worldedit.command.parse-error.unterminated-quote");
            case -4 -> TranslatableComponent.of("worldedit.command.parse-error.expected-whitespace-after-quote");
            default -> throw new IllegalStateException("Invalid parser error");
        });
    }
}
