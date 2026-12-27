// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

import com.sk89q.worldedit.util.formatting.text.format.Style;
import java.util.List;

record TranslatableComponentImpl(dev.rustfabric.worldedit.adventure.text.TranslatableComponent asAdventure,
        Style style, List<Component> children, List<Component> args) implements TranslatableComponent {
    @Override public String key() { return asAdventure.key(); }

    @Override public TranslatableComponent key(String value) {
        return new TranslatableComponentImpl(asAdventure.key(value), style, children, args);
    }

    @Override public TranslatableComponent children(List<Component> values) {
        var copy = List.copyOf(values);
        return new TranslatableComponentImpl(asAdventure.children(copy.stream().map(Component::asAdventure).toList()),
            style, copy, args);
    }

    @Override public TranslatableComponent style(Style next) {
        return new TranslatableComponentImpl(asAdventure.style(next.asAdventure()), next, children, args);
    }

    @Override public TranslatableComponent args(Component... values) { return args(List.of(values)); }

    @Override public TranslatableComponent args(List<? extends Component> values) {
        List<Component> copy = List.copyOf(values);
        return new TranslatableComponentImpl(
            asAdventure.arguments(copy.stream().map(Component::asAdventure).toList()), style, children, copy);
    }

    @Override public TranslatableComponent.Builder toBuilder() {
        return TranslatableComponent.builder(key()).args(args).style(style).append(children);
    }

    @Override public String toString() {
        return "TranslatableComponentImpl{key=" + key() + ", args=" + args
            + ", children=" + children + ", style=" + style + "}";
    }
}
