// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.renderer;

import com.sk89q.worldedit.util.formatting.text.Component;
import java.text.MessageFormat;
import java.util.function.BiFunction;

/** Older entry point for the same locale-sensitive component renderer. */
public abstract class FriendlyComponentRenderer<C> implements ComponentRenderer<C> {

    public static <C> FriendlyComponentRenderer<C> from(BiFunction<C, String, MessageFormat> lookup) {
        return new FriendlyComponentRenderer<>() {
            @Override protected MessageFormat translation(C context, String key) {
                return lookup.apply(context, key);
            }
        };
    }

    @Override public Component render(Component component, C context) {
        return TranslatableComponentRenderer.<C>from(this::translation).render(component, context);
    }

    protected abstract MessageFormat translation(C context, String key);
}
