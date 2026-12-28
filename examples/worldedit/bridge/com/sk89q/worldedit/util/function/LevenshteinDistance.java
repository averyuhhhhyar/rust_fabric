// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.function;

import com.google.common.base.Function;
import com.sk89q.util.StringUtil;
import java.util.Locale;
import java.util.Objects;
import java.util.regex.Pattern;

/** Legacy matching policy with the same UTF-16 metric as command suggestions. */
public class LevenshteinDistance implements Function<String, Integer> {
    public static final Pattern STANDARD_CHARS = Pattern.compile("[ _\\-]");
    private final String base;
    private final boolean caseSensitive;
    private final Pattern excluded;

    public LevenshteinDistance(String base, boolean caseSensitive) {
        this(base, caseSensitive, null);
    }

    public LevenshteinDistance(String base, boolean caseSensitive, Pattern excluded) {
        this.caseSensitive = caseSensitive;
        this.excluded = excluded;
        this.base = filter(fold(Objects.requireNonNull(base)));
    }

    private String fold(String text) {
        return caseSensitive ? text : text.toLowerCase(Locale.ROOT);
    }

    private String filter(String text) {
        return excluded == null ? text : excluded.matcher(text).replaceAll("");
    }

    @Override public Integer apply(String input) {
        // Upstream filters the query before folding it, in reverse order to the base.
        return input == null ? null : distance(base, fold(filter(input)));
    }

    public static int distance(String left, String right) {
        return StringUtil.getLevenshteinDistance(left, right);
    }
}
