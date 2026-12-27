// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.renderer;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;

public abstract class AbstractComponentRenderer<C> implements ComponentRenderer<C> {
    @Override public Component render(Component component, C context) {
        if (component instanceof TextComponent text) return renderText(text, context);
        if (component instanceof TranslatableComponent message) return renderTranslatable(message, context);
        return component;
    }

    protected abstract Component renderText(TextComponent text, C context);
    protected abstract Component renderTranslatable(TranslatableComponent message, C context);
}
