// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.command;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import dev.rustfabric.worldedit.SuggestionRanges;
import java.util.ArrayList;
import java.util.List;

/** Compatibility surface for full-string suggestions. */
public class CommandUtil {
    public static Component createNewCommandReplacementText(String command) {
        var replacement = TextComponent.of(command)
            .decoration(TextDecoration.UNDERLINED, true)
            .clickEvent(ClickEvent.suggestCommand(command));
        return TextComponent.builder("Please use ", TextColor.GOLD)
            .append(replacement).append(" instead.").build();
    }

    public static List<String> fixSuggestions(String arguments, List<FullStringSuggestion> suggestions) {
        // The no-space case must not touch the list, including a null one.
        if (arguments.indexOf(' ') < 0) return List.of();
        var entries = suggestions.toArray(FullStringSuggestion[]::new);
        if (entries.length == 0) return List.of();
        int[] rows = new int[Math.addExact(1, Math.multiplyExact(4, entries.length))];
        for (int n = 0; n < entries.length; n++) {
            // Defer a null element to its own output position. A malformed
            // earlier range must still throw first, as it does in the stream.
            if (entries[n] == null) {
                rows[4 * n + 1] = Integer.MAX_VALUE;
            } else {
                rows[4 * n + 1] = entries[n].replaceStart();
                rows[4 * n + 2] = entries[n].replaceEnd();
            }
        }
        int count = SuggestionRanges.plan(arguments.toCharArray(), rows);
        if (count < 0 || count > entries.length) throw new IllegalStateException("Invalid suggestion plan");
        var result = new ArrayList<String>(count);
        int word = rows[0];
        for (int n = 0; n < count; n++) {
            int at = 4 * n + 1;
            var suggestion = entries[rows[at]];
            int prefixEnd = rows[at + 1];
            int tail = rows[at + 2];
            int cut = rows[at + 3];
            String text = suggestion.escapedText();
            if (cut != 0) {
                if (!arguments.regionMatches(true, suggestion.replaceStart(), text, 0, cut)) continue;
                text = text.substring(cut);
            }
            result.add(arguments.substring(word, prefixEnd) + text + arguments.substring(tail));
        }
        return List.copyOf(result);
    }
}
