// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.formatting;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.renderer.TranslatableComponentRenderer;
import java.text.MessageFormat;
import java.util.Locale;
import java.util.ResourceBundle;

/** Component formatting for the built-in parser vocabulary. */
public final class WorldEditText {
    private static final TranslatableComponentRenderer<Locale> RENDERER =
        TranslatableComponentRenderer.from(WorldEditText::lookup);

    private WorldEditText() {}

    private static MessageFormat lookup(Locale locale, String key) {
        // Do not select the process language when an explicit locale needs the root messages.
        var messages = ResourceBundle.getBundle("com.sk89q.worldedit.util.formatting.parser", locale,
            ResourceBundle.Control.getNoFallbackControl(ResourceBundle.Control.FORMAT_DEFAULT));
        if (!messages.containsKey(key)) return null;
        return new MessageFormat(messages.getString(key).replace("'", "''"), locale);
    }

    public static Component format(Component component, Locale locale) {
        return RENDERER.render(component, locale);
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
