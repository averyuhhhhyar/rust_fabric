// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.minecraft.util.commands;

import dev.rustfabric.worldedit.LegacyArguments;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Pattern;

@Deprecated
public class CommandContext {
    private static final Pattern FLAGS = Pattern.compile("-[a-zA-Z?]+");

    protected final String command;
    protected final List<String> parsedArgs;

    protected final List<Integer> originalArgIndices;
    protected final String[] originalArgs;
    protected final Set<Character> booleanFlags = new HashSet<>();
    protected final Map<Character, String> valueFlags = new HashMap<>();
    protected final SuggestionContext suggestionContext;
    protected final CommandLocals locals;

    public static String[] split(String args) {
        return args.split(" ", -1);
    }

    public CommandContext(String args) throws CommandException {
        this(split(args), null);
    }

    public CommandContext(String[] args) throws CommandException {
        this(args, null);
    }

    public CommandContext(String args, Set<Character> valueFlags) throws CommandException {
        this(split(args), valueFlags);
    }

    public CommandContext(String args, Set<Character> valueFlags, boolean allowHangingFlag)
            throws CommandException {
        this(split(args), valueFlags, allowHangingFlag, new CommandLocals());
    }

    public CommandContext(String[] args, Set<Character> valueFlags) throws CommandException {
        this(args, valueFlags, false, null);
    }

    public CommandContext(String[] args, Set<Character> flags, boolean hanging, CommandLocals locals)
            throws CommandException {
        this(args, flags, hanging, locals, true);
    }

    public CommandContext(String[] args, Set<Character> flags, boolean hanging, CommandLocals locals,
                          boolean parseFlags) throws CommandException {
        originalArgs = args;
        command = args[0];
        this.locals = locals == null ? new CommandLocals() : locals;

        var indices = new ArrayList<Integer>(args.length);
        var words = new ArrayList<String>(args.length);
        int[] ends = quoteEnds(args);
        for (int i = 1; i < args.length; i++) {
            String word = args[i];
            if (word.isEmpty()) continue;
            // Upstream records even an empty quoted field before dropping its
            // value. This shifts getJoinedStrings for following arguments.
            indices.add(i);
            int end = ends[i];
            if (end > 0) {
                var quoted = new StringBuilder(word);
                while (i + 1 < end) quoted.append(' ').append(args[++i]);
                word = quoted.substring(1, quoted.length() - 1);
            }
            if (!word.isEmpty()) words.add(word);
        }
        originalArgIndices = new ArrayList<>(indices.size());
        parsedArgs = new ArrayList<>(words.size());
        boolean trailing = args.length > 1 && args[args.length - 1].isEmpty();
        suggestionContext = parse(words, indices, flags == null ? Collections.emptySet() : flags,
                                  hanging, parseFlags, trailing);
    }

    private static int[] quoteEnds(String[] raw) {
        // Keep String identities and malformed UTF-16 intact. A one-unit
        // quote can open a span but cannot terminate one.
        char[] first = new char[raw.length];
        int[] ends = new int[raw.length];
        for (int i = 1; i < raw.length; i++) {
            String word = raw[i];
            if (word == null || word.isEmpty()) {
                ends[i] = word == null ? -2 : -1;
            } else {
                first[i] = word.charAt(0);
                if (word.length() > 1) ends[i] = word.charAt(word.length() - 1);
            }
        }
        int bad = LegacyArguments.spans(first, ends);
        if (bad >= 0) {
            // Let the VM report the same failed operation as the legacy parser.
            if (ends[bad] == -3) {
                String arg2 = raw[bad];
                arg2.charAt(arg2.length() - 1);
            } else {
                String arg = raw[bad];
                arg.isEmpty();
            }
        }
        if (bad != -1) throw new IllegalStateException("Invalid command field bounds");
        return ends;
    }

    private SuggestionContext parse(List<String> words, List<Integer> indices, Set<Character> flags,
                                    boolean hanging, boolean parseFlags, boolean trailing)
            throws CommandException {
        SuggestionContext result = SuggestionContext.hangingValue();
        for (int next = 0; next < words.size();) {
            String arg = words.get(next++);
            result = SuggestionContext.hangingValue();
            if (!parseFlags || !FLAGS.matcher(arg).matches()) {
                parsedArgs.add(arg);
                originalArgIndices.add(indices.get(next - 1));
                if (parseFlags && !trailing) result = SuggestionContext.lastValue();
                continue;
            }
            // Flags may be a custom set. Call contains in source order only
            // for actual flag groups, after taking a snapshot of raw words.
            for (int i = 1; i < arg.length(); i++) {
                char flag = arg.charAt(i);
                if (!flags.contains(flag)) {
                    booleanFlags.add(flag);
                    continue;
                }
                if (valueFlags.containsKey(flag)) {
                    throw new CommandException("Value flag '" + flag + "' already given");
                }
                if (next == words.size()) {
                    if (!hanging) throw new CommandException("No value specified for the '-" + flag + "' flag.");
                    result = SuggestionContext.flag(flag);
                    break;
                }
                valueFlags.put(flag, words.get(next++));
                if (!trailing) result = SuggestionContext.flag(flag);
            }
        }
        return result;
    }

    public SuggestionContext getSuggestionContext() {
        return suggestionContext;
    }

    public String getCommand() {
        return command;
    }

    public boolean matches(String command) {
        return this.command.equalsIgnoreCase(command);
    }

    public String getString(int index) {
        return parsedArgs.get(index);
    }

    public String getString(int index, String def) {
        return index < parsedArgs.size() ? parsedArgs.get(index) : def;
    }

    public String getJoinedStrings(int initialIndex) {
        initialIndex = originalArgIndices.get(initialIndex);
        StringBuilder buffer = new StringBuilder(originalArgs[initialIndex]);
        for (int i = initialIndex + 1; i < originalArgs.length; ++i) {
            buffer.append(" ").append(originalArgs[i]);
        }
        return buffer.toString();
    }

    public String getRemainingString(int start) {
        return getString(start, parsedArgs.size() - 1);
    }

    public String getString(int start, int end) {
        StringBuilder buffer = new StringBuilder(parsedArgs.get(start));
        for (int i = start + 1; i < end + 1; ++i) {
            buffer.append(" ").append(parsedArgs.get(i));
        }
        return buffer.toString();
    }

    public int getInteger(int index) throws NumberFormatException {
        return Integer.parseInt(parsedArgs.get(index));
    }

    public int getInteger(int index, int def) throws NumberFormatException {
        return index < parsedArgs.size() ? Integer.parseInt(parsedArgs.get(index)) : def;
    }

    public double getDouble(int index) throws NumberFormatException {
        return Double.parseDouble(parsedArgs.get(index));
    }

    public double getDouble(int index, double def) throws NumberFormatException {
        return index < parsedArgs.size() ? Double.parseDouble(parsedArgs.get(index)) : def;
    }

    public String[] getSlice(int index) {
        return slice(originalArgs, index, 0);
    }

    public String[] getPaddedSlice(int index, int padding) {
        return slice(originalArgs, index, padding);
    }

    private static String[] slice(String[] originalArgs, int index, int padding) {
        String[] slice = new String[originalArgs.length - index + padding];
        System.arraycopy(originalArgs, index, slice, padding, originalArgs.length - index);
        return slice;
    }

    public String[] getParsedSlice(int index) {
        return slice(parsedArgs.toArray(String[]::new), index, 0);
    }

    public String[] getParsedPaddedSlice(int index, int padding) {
        return slice(parsedArgs.toArray(String[]::new), index, padding);
    }

    public boolean hasFlag(char ch) {
        return booleanFlags.contains(ch) || valueFlags.containsKey(ch);
    }

    public Set<Character> getFlags() {
        return booleanFlags;
    }

    public Map<Character, String> getValueFlags() {
        return valueFlags;
    }

    public String getFlag(char ch) {
        return valueFlags.get(ch);
    }

    public String getFlag(char ch, String def) {
        final String value = valueFlags.get(ch);
        if (value == null) {
            return def;
        }

        return value;
    }

    public int getFlagInteger(char ch) throws NumberFormatException {
        return Integer.parseInt(valueFlags.get(ch));
    }

    public int getFlagInteger(char ch, int def) throws NumberFormatException {
        final String value = valueFlags.get(ch);
        if (value == null) {
            return def;
        }

        return Integer.parseInt(value);
    }

    public double getFlagDouble(char ch) throws NumberFormatException {
        return Double.parseDouble(valueFlags.get(ch));
    }

    public double getFlagDouble(char ch, double def) throws NumberFormatException {
        final String value = valueFlags.get(ch);
        if (value == null) {
            return def;
        }

        return Double.parseDouble(value);
    }

    public int argsLength() {
        return parsedArgs.size();
    }

    public CommandLocals getLocals() {
        return locals;
    }
}
