// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.event;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.util.NameMap;
import java.util.Locale;
import java.util.Objects;

public final class HoverEvent {
    public enum Action {
        SHOW_TEXT, SHOW_ITEM, SHOW_ENTITY;

        public static final NameMap<Action> NAMES = NameMap.create(values(), Action::toString);
        private final String key = name().toLowerCase(Locale.ROOT);

        public boolean readable() { return true; }
        @Override public String toString() { return key; }
    }

    private final Action action;
    private final Component value;

    private HoverEvent(Action action, Component value) {
        this.action = Objects.requireNonNull(action);
        this.value = Objects.requireNonNull(value);
    }

    public static HoverEvent of(Action action, Component value) { return new HoverEvent(action, value); }
    public static HoverEvent showText(Component text) { return of(Action.SHOW_TEXT, text); }
    public static HoverEvent showItem(Component item) { return of(Action.SHOW_ITEM, item); }
    public static HoverEvent showEntity(Component entity) { return of(Action.SHOW_ENTITY, entity); }
    public Action action() { return action; }
    public Component value() { return value; }

    public static HoverEvent fromAdventure(dev.rustfabric.worldedit.adventure.text.event.HoverEvent<?> event) {
        return event != null && event.value() instanceof dev.rustfabric.worldedit.adventure.text.Component text
            ? showText(Component.fromAdventure(text)) : null;
    }

    public dev.rustfabric.worldedit.adventure.text.event.HoverEvent<?> asAdventure() {
        // SHOW_ITEM and SHOW_ENTITY carry arbitrary text here, typed payloads in Adventure.
        return action == Action.SHOW_TEXT
            ? dev.rustfabric.worldedit.adventure.text.event.HoverEvent.showText(value.asAdventure()) : null;
    }

    @Override public String toString() { return "HoverEvent{action=" + action + ", value=" + value + "}"; }
    @Override public int hashCode() { return 31 * action.hashCode() + value.hashCode(); }
    @Override public boolean equals(Object other) {
        return other instanceof HoverEvent event && event.action == action && event.value.equals(value);
    }
}
