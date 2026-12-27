// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.renderer;

import com.sk89q.worldedit.util.formatting.text.Component;

@FunctionalInterface
public interface ComponentRenderer<C> {
    Component render(Component component, C context);
}
