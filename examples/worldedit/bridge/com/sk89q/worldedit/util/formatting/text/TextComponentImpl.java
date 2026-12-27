// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.format.Style;
import java.util.List;

record TextComponentImpl(dev.rustfabric.worldedit.adventure.text.TextComponent asAdventure,
        Style style, List<Component> children) implements TextComponent {
    @Override public String content() { return asAdventure.content(); }

    @Override public TextComponent content(String value) {
        return new TextComponentImpl(asAdventure.content(value), style, children);
    }

    @Override public TextComponent children(List<Component> values) {
        var copy = List.copyOf(values);
        return new TextComponentImpl(asAdventure.children(copy.stream().map(Component::asAdventure).toList()),
            style, copy);
    }

    @Override public TextComponent style(Style next) {
        return new TextComponentImpl(asAdventure.style(next.asAdventure()), next, children);
    }

    @Override public String toString() {
        return "TextComponentImpl{content=" + content()
            + ", children=" + children + ", style=" + style + "}";
    }
}
