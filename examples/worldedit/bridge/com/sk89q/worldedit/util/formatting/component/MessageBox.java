// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.component;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import dev.rustfabric.worldedit.ChatLayout;
import java.util.ArrayDeque;
import java.util.stream.IntStream;

public class MessageBox extends TextComponentProducer {
    private final TextColor borderColor;
    private final TextComponentProducer contents;

    public MessageBox(String title, TextComponentProducer contents) {
        this(title, contents, TextColor.YELLOW);
    }

    @SuppressWarnings("this-escape")
    public MessageBox(String title, TextComponentProducer contents, TextColor color) {
        this.borderColor = color;
        append(centerAndBorder(TextComponent.of(title))).newline();
        this.contents = contents;
    }

    protected Component centerAndBorder(TextComponent text) {
        // Pass literal widths together. A translatable subtree has no fixed client width.
        var widths = IntStream.builder();
        var pending = new ArrayDeque<TextComponent>();
        pending.add(text);
        while (!pending.isEmpty()) {
            var literal = pending.removeLast();
            widths.add(literal.content().length());
            for (var child : literal.children()) {
                if (child instanceof TextComponent next) pending.add(next);
            }
        }
        int side = ChatLayout.border(widths.build().toArray());
        var line = TextComponent.builder();
        if (side > 1) line.append(border(side));
        if (side > 0) line.append(TextComponent.space());
        line.append(text);
        if (side > 0) line.append(TextComponent.space());
        if (side > 1) line.append(border(side));
        return line.build();
    }

    private TextComponent border(int side) {
        return TextComponent.of("-".repeat(side - 1), borderColor, TextDecoration.STRIKETHROUGH);
    }

    public TextComponentProducer getContents() { return contents; }

    @Override public TextComponent create() {
        append(contents.create());
        return super.create();
    }
}
