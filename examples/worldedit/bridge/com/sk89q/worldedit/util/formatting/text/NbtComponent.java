// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text;

public interface NbtComponent<C extends NbtComponent<C, B>, B extends NbtComponentBuilder<C, B>>
        extends BuildableComponent<C, B> {
    String nbtPath();
    C nbtPath(String path);
    boolean interpret();
    C interpret(boolean interpret);
}
