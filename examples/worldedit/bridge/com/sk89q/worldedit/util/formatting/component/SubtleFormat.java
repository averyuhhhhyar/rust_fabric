// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.component;

import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;

public class SubtleFormat extends TextComponentProducer {
    private SubtleFormat() {}

    public static TextComponent wrap(String... texts) {
        var line = TextComponent.builder().color(TextColor.GRAY);
        for (var text : texts) line.append(text);
        return line.build();
    }
}
