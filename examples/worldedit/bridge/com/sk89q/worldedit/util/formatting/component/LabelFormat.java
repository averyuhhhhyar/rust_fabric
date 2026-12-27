// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.component;

import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;

public class LabelFormat extends TextComponentProducer {
    private LabelFormat() {}

    public static TextComponent wrap(String... texts) {
        return colored(TextColor.YELLOW, texts);
    }
}
