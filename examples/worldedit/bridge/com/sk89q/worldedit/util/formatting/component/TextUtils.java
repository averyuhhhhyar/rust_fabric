// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.component;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import java.util.List;
import java.util.Locale;

public class TextUtils {
    private TextUtils() {}

    public static Component join(List<Component> values, Component separator) {
        return TextComponent.join(separator, values);
    }

    public static Locale getLocaleByMinecraftTag(String tag) {
        return tag == null ? Locale.US : Locale.forLanguageTag(tag.replace('_', '-'));
    }
}
