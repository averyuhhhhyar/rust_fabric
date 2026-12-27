// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.component;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;

/** Mutable command output, with a fresh builder after reset and immutable snapshots on create. */
public class TextComponentProducer {
    private TextComponent.Builder builder = TextComponent.builder();

    static TextComponent colored(TextColor color, String[] texts) {
        var line = TextComponent.builder().color(color);
        for (var text : texts) line.append(text);
        return line.build();
    }

    public TextComponent.Builder getBuilder() { return builder; }

    public TextComponentProducer append(Component component) {
        getBuilder().append(component);
        return this;
    }

    public TextComponentProducer append(String text) { return append(TextComponent.of(text)); }
    public TextComponentProducer newline() { return append(TextComponent.newline()); }
    public TextComponent create() { return builder.build(); }

    public TextComponentProducer reset() {
        builder = TextComponent.builder();
        return this;
    }
}
