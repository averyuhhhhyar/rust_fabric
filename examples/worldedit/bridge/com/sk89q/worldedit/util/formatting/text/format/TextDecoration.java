// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.format;

import com.sk89q.worldedit.util.formatting.text.util.NameMap;
import java.util.Collections;
import java.util.EnumSet;
import java.util.Set;

public enum TextDecoration implements TextFormat {
    OBFUSCATED, BOLD, STRIKETHROUGH, UNDERLINED, ITALIC;

    public static final NameMap<TextDecoration> NAMES = NameMap.create(values(), TextDecoration::toString);
    final dev.rustfabric.worldedit.adventure.text.format.TextDecoration decoration =
        dev.rustfabric.worldedit.adventure.text.format.TextDecoration.valueOf(name());

    @Override public String toString() { return decoration.toString(); }

    public static Set<TextDecoration> setOf(TextDecoration... values) {
        var set = EnumSet.noneOf(TextDecoration.class);
        Collections.addAll(set, values);
        return Collections.unmodifiableSet(set);
    }

    public enum State {
        NOT_SET, FALSE, TRUE;

        final dev.rustfabric.worldedit.adventure.text.format.TextDecoration.State state =
            dev.rustfabric.worldedit.adventure.text.format.TextDecoration.State.valueOf(name());

        public static State byBoolean(boolean value) { return value ? TRUE : FALSE; }
        public static State byBoolean(Boolean value) { return value == null ? NOT_SET : byBoolean(value.booleanValue()); }
        @Override public String toString() { return this == NOT_SET ? "null" : Boolean.toString(this == TRUE); }
    }
}
