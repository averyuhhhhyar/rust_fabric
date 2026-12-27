// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.formatting;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.KeybindComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.renderer.TranslatableComponentRenderer;
import com.sk89q.worldedit.util.formatting.text.serializer.plain.PlainComponentSerializer;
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
        var platform = WorldEdit.getInstance().getPlatformManager().getPreferred(Capability.CONFIGURATION);
        var translations = platform.value().map(Platform::getTranslationManager).orElse(null);
        // Parser consumers can also run detached, before platform registration.
        return translations == null ? RENDERER.render(component, locale) : translations.convertText(component, locale);
    }

    private static final PlainComponentSerializer PLAIN =
        new PlainComponentSerializer(KeybindComponent::keybind, WorldEditText::untranslated);

    public static String reduceToText(Component component, Locale locale) {
        return PLAIN.serialize(format(component, locale));
    }

    private static String untranslated(TranslatableComponent missing) {
        var args = missing.args();
        if (args.isEmpty()) return missing.key();
        // The command renderer retains both the reduced arguments and their component diagnostics.
        var result = new StringBuilder(missing.key()).append('[');
        for (int i = 0; i < args.size(); ++i) {
            if (i != 0) result.append(", ");
            PLAIN.serialize(result, args.get(i));
        }
        for (int i = 0; i < args.size(); ++i) {
            if (i != 0) result.append(", ");
            result.append(args.get(i));
        }
        return result.append(']').toString();
    }
}
