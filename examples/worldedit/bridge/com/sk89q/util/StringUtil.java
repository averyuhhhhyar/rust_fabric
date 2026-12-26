// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.util;

import com.google.common.base.CharMatcher;
import com.google.common.collect.ImmutableList;
import dev.rustfabric.worldedit.Strings;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Pattern;

/**
 * Maintain Java's UTF-16 offsets, collection order and caller-defined predicates.
 * Rust processes bracket spans and edit distances in bulk.
 */
public final class StringUtil {
    private StringUtil() {}

    public static String trimLength(String text, int length) {
        return text.length() > length ? text.substring(0, length) : text;
    }

    public static String joinString(String[] words, String separator) {
        return joinString(words, separator, 0);
    }

    public static String joinString(String[] words, String separator, int first) {
        return joinString((Object[]) words, separator, first);
    }

    public static String joinQuotedString(String[] words, String separator, int first, String quote) {
        if (words.length == 0) return "";
        var result = new StringBuilder().append(quote).append(words[first]).append(quote);
        for (int i = first + 1; i < words.length; i++) {
            result.append(separator).append(quote).append(words[i]).append(quote);
        }
        return result.toString();
    }

    public static String joinString(Object[] words, String separator, int first) {
        if (words.length == 0) return "";
        var result = new StringBuilder(words[first].toString());
        for (int i = first + 1; i < words.length; i++) result.append(separator).append(words[i]);
        return result.toString();
    }

    public static String joinString(int[] numbers, String separator, int first) {
        if (numbers.length == 0) return "";
        var result = new StringBuilder().append(numbers[first]);
        for (int i = first + 1; i < numbers.length; i++) result.append(separator).append(numbers[i]);
        return result.toString();
    }

    public static String joinString(Collection<?> values, String separator, int first) {
        // The upstream collection overload retains the separator before a nonzero start.
        var result = new StringBuilder();
        int index = 0;
        for (Object value : values) {
            if (index >= first) {
                if (index > 0) result.append(separator);
                result.append(value);
            }
            index++;
        }
        return result.toString();
    }

    public static int getLevenshteinDistance(String left, String right) {
        if (left == null || right == null) throw new IllegalArgumentException("Strings must not be null");
        if (left.isEmpty()) return right.length();
        if (right.isEmpty()) return left.length();
        if (left.equals(right)) return 0;
        return Strings.distance(left.toCharArray(), right.toCharArray());
    }

    public static <T extends Enum<?>> T lookup(Map<String, T> table, String name, boolean fuzzy) {
        String normalized = name.replace(" ", "").replace("_", "").toLowerCase(Locale.ROOT);
        T exact = table.get(normalized);
        if (!fuzzy || exact != null) return exact;

        // One native call for all plausible keys. Keep values in the caller's traversal order.
        // Some providers reuse one mutable Map.Entry cursor throughout iteration.
        record Candidate<V>(String key, V value) {}
        var entries = new ArrayList<Candidate<T>>();
        int size = 0;
        for (var entry : table.entrySet()) {
            String key = entry.getKey();
            if (key.charAt(0) == normalized.charAt(0) && Math.abs(key.length() - normalized.length()) <= 1) {
                entries.add(new Candidate<>(key, entry.getValue()));
                size = Math.addExact(size, key.length());
            }
        }
        if (entries.isEmpty()) return null;
        var keys = new char[size];
        var lengths = new int[entries.size()];
        int offset = 0;
        for (int i = 0; i < lengths.length; i++) {
            String key = entries.get(i).key();
            lengths[i] = key.length();
            key.getChars(0, key.length(), keys, offset);
            offset += key.length();
        }
        int index = Strings.nearest(normalized.toCharArray(), keys, lengths);
        return index < 0 ? null : entries.get(index).value();
    }

    public static int findMatchingCloseBracket(String input, int start) {
        if (start >= input.length()) return -1;
        if (start < 0) input.charAt(start); // Retain the JVM's exact diagnostic.
        return Strings.close(input.toCharArray(), start);
    }

    public static List<String> splitOutsideBrackets(String input, CharMatcher delimiters) {
        ImmutableList.Builder<String> parts = ImmutableList.builder();
        int[] ends = null;
        int count = 0;
        int index = 0;
        int start = 0;
        for (int i = 0; i < input.length(); i++) {
            char c = input.charAt(i);
            if (c == '[' || c == '{') {
                if (ends == null) {
                    // Each complete group spans at least two units. One trailing open may be incomplete.
                    ends = new int[(input.length() >>> 1) + 1];
                    count = Strings.boundaries(input.toCharArray(), ends);
                }
                if (index >= count) throw new IllegalStateException("Missing bracket boundary");
                i = ends[index++];
                if (i == -1) break;
            } else if (delimiters.matches(c)) {
                parts.add(input.substring(start, i));
                start = i + 1;
            }
        }
        parts.add(input.substring(start));
        return parts.build();
    }

    public static Pattern convertGlobToRegex(String glob) {
        return Pattern.compile("^" + glob.replace("*", ".*").replace("?", ".") + "$");
    }
}
