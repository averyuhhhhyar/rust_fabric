// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.event;

import com.sk89q.worldedit.util.formatting.text.util.NameMap;
import dev.rustfabric.worldedit.adventure.text.event.ClickEvent.Payload;
import java.util.Locale;
import java.util.Objects;

/** Preserve legacy text payloads even when Adventure requires a typed page or validated URL. */
public final class ClickEvent {
    public enum Action {
        OPEN_URL, OPEN_FILE, RUN_COMMAND, SUGGEST_COMMAND, CHANGE_PAGE, COPY_TO_CLIPBOARD;

        public static final NameMap<Action> NAMES = NameMap.create(values(), Action::toString);
        private final String key = name().toLowerCase(Locale.ROOT);

        public boolean readable() { return this != OPEN_FILE; }
        @Override public String toString() { return key; }
    }

    private final Action action;
    private final String value;

    private ClickEvent(Action action, String value) {
        this.action = Objects.requireNonNull(action);
        this.value = Objects.requireNonNull(value);
    }

    public static ClickEvent of(Action action, String value) { return new ClickEvent(action, value); }
    public static ClickEvent openUrl(String url) { return of(Action.OPEN_URL, url); }
    public static ClickEvent openFile(String file) { return of(Action.OPEN_FILE, file); }
    public static ClickEvent runCommand(String command) { return of(Action.RUN_COMMAND, command); }
    public static ClickEvent suggestCommand(String command) { return of(Action.SUGGEST_COMMAND, command); }
    public static ClickEvent changePage(String page) { return of(Action.CHANGE_PAGE, page); }
    public static ClickEvent changePage(int page) { return changePage(Integer.toString(page)); }
    public static ClickEvent copyToClipboard(String value) { return of(Action.COPY_TO_CLIPBOARD, value); }
    public Action action() { return action; }
    public String value() { return value; }

    public static ClickEvent fromAdventure(dev.rustfabric.worldedit.adventure.text.event.ClickEvent<?> event) {
        if (event == null) return null;
        var key = Action.NAMES.value(event.action().name()).orElse(null);
        if (key == null) return null;
        return switch (event.payload()) {
            case Payload.Int number -> changePage(number.integer());
            case Payload.Text text -> of(key, text.value());
            default -> null;
        };
    }

    public dev.rustfabric.worldedit.adventure.text.event.ClickEvent<?> asAdventure() {
        try {
            return switch (action) {
                case OPEN_URL -> dev.rustfabric.worldedit.adventure.text.event.ClickEvent.openUrl(value);
                case OPEN_FILE -> dev.rustfabric.worldedit.adventure.text.event.ClickEvent.openFile(value);
                case RUN_COMMAND -> dev.rustfabric.worldedit.adventure.text.event.ClickEvent.runCommand(value);
                case SUGGEST_COMMAND -> dev.rustfabric.worldedit.adventure.text.event.ClickEvent.suggestCommand(value);
                case CHANGE_PAGE -> dev.rustfabric.worldedit.adventure.text.event.ClickEvent.changePage(Integer.parseInt(value));
                case COPY_TO_CLIPBOARD -> dev.rustfabric.worldedit.adventure.text.event.ClickEvent.copyToClipboard(value);
            };
        } catch (IllegalArgumentException incompatible) {
            // WorldEdit accepts these strings until its serializer evaluates the payload.
            return null;
        }
    }

    @Override public String toString() { return "ClickEvent{action=" + action + ", value=" + value + "}"; }
    @Override public int hashCode() { return 31 * action.hashCode() + value.hashCode(); }
    @Override public boolean equals(Object other) {
        return other instanceof ClickEvent event && event.action == action && event.value.equals(value);
    }
}
