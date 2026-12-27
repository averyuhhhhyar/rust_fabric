// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

public interface NbtComponentBuilder<C extends NbtComponent<C, B>, B extends NbtComponentBuilder<C, B>>
        extends ComponentBuilder<C, B> {
    B nbtPath(String path);
    B interpret(boolean interpret);
}
