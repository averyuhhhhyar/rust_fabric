// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.format.TextColor;

public interface ComponentBuilders {
    static TextComponent.Builder text() { return TextComponent.builder(); }
    static TextComponent.Builder text(String content, TextColor color) { return TextComponent.builder(content, color); }
    static TextComponent.Builder text(String content) { return TextComponent.builder(content); }
    static TextComponent.Builder text(char value) { return text(String.valueOf(value)); }
    static TextComponent.Builder text(double value) { return text(String.valueOf(value)); }
    static TextComponent.Builder text(float value) { return text(String.valueOf(value)); }
    static TextComponent.Builder text(int value) { return text(String.valueOf(value)); }
    static TextComponent.Builder text(long value) { return text(String.valueOf(value)); }
    static TranslatableComponent.Builder translatable() { return TranslatableComponent.builder(); }
    static TranslatableComponent.Builder translatable(String key) { return TranslatableComponent.builder(key); }
}
