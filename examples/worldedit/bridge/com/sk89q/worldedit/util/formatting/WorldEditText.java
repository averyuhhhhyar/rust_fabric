// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.formatting;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import dev.rustfabric.worldedit.adventure.text.renderer.TranslatableComponentRenderer;
import java.text.MessageFormat;
import java.util.Locale;
import java.util.ResourceBundle;

/** Component formatting for the built-in parser vocabulary. */
public final class WorldEditText {
    private static final TranslatableComponentRenderer<Locale> RENDERER =
        new TranslatableComponentRenderer<>() {
            @Override
            protected MessageFormat translate(String key, Locale locale) { return lookup(locale, key); }
        };

    private WorldEditText() {}

    private static MessageFormat lookup(Locale locale, String key) {
        var messages = ResourceBundle.getBundle("com.sk89q.worldedit.util.formatting.parser", locale);
        if (!messages.containsKey(key)) return null;
        return new MessageFormat(messages.getString(key).replace("'", "''"), locale);
    }

    public static Component format(Component component, Locale locale) {
        return Component.fromAdventure(RENDERER.render(component.asAdventure(), locale));
    }

    public static String reduceToText(Component component, Locale locale) {
        var result = new StringBuilder();
        append(result, format(component, locale));
        return result.toString();
    }

    private static void append(StringBuilder result, Component component) {
        if (component instanceof TextComponent literal) result.append(literal.content());
        if (component instanceof TranslatableComponent missing) result.append(missing.key());
        for (var child : component.children()) append(result, child);
    }
}
