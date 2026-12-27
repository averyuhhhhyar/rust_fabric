// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.event.platform;

import com.sk89q.worldedit.event.Event;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.command.FullStringSuggestion;
import java.util.Collections;
import java.util.List;
import java.util.Objects;

/** Subscribers can replace the current list or append to a mutable list supplied by an earlier subscriber. */
public class CommandSuggestionEvent extends Event {
    private final Actor actor;
    private final String arguments;
    private List<FullStringSuggestion> suggestions = Collections.emptyList();

    public CommandSuggestionEvent(Actor actor, String arguments) {
        this.actor = Objects.requireNonNull(actor);
        this.arguments = Objects.requireNonNull(arguments);
    }

    public Actor getActor() { return actor; }
    public String getArguments() { return arguments; }
    public List<FullStringSuggestion> getSuggestions() { return suggestions; }

    public void setSuggestions(List<FullStringSuggestion> suggestions) {
        this.suggestions = Objects.requireNonNull(suggestions);
    }
}
