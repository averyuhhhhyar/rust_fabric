// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.kyori;

import dev.rustfabric.worldedit.adventure.key.InvalidKeyException;

public interface Key extends Comparable<Key> {
    String MINECRAFT_NAMESPACE = dev.rustfabric.worldedit.adventure.key.Key.MINECRAFT_NAMESPACE;

    static Key of(String input) { return of(input, ':'); }

    static Key of(String input, char separator) {
        try {
            return new ResourceKey(dev.rustfabric.worldedit.adventure.key.Key.key(input, separator));
        } catch (InvalidKeyException invalid) {
            throw new ParseException(invalid);
        }
    }

    static Key of(String namespace, String value) {
        try {
            return new ResourceKey(dev.rustfabric.worldedit.adventure.key.Key.key(namespace, value));
        } catch (InvalidKeyException invalid) {
            throw new ParseException(invalid);
        }
    }

    String namespace();
    String value();
    String asString();

    final class ParseException extends RuntimeException {
        private static final long serialVersionUID = 1L;

        private ParseException(InvalidKeyException invalid) {
            super((dev.rustfabric.worldedit.adventure.key.Key.parseableNamespace(invalid.keyNamespace())
                    ? "Non [a-z0-9/._-] character in path of location: "
                    : "Non [a-z0-9_.-] character in namespace of location: ")
                + invalid.keyNamespace() + ":" + invalid.keyValue());
        }
    }
}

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
