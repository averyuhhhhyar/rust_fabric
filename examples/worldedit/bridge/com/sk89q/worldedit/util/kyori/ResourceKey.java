// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.kyori;

record ResourceKey(dev.rustfabric.worldedit.adventure.key.Key key) implements Key {
    @Override public String namespace() { return key.namespace(); }
    @Override public String value() { return key.value(); }
    @Override public String asString() { return key.asString(); }
    @Override public String toString() { return asString(); }
    @Override public int compareTo(Key other) {
        int result = value().compareTo(other.value());
        return Integer.signum(result == 0 ? namespace().compareTo(other.namespace()) : result);
    }
}
