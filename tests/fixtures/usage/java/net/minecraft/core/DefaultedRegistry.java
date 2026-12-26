package net.minecraft.core;

import net.minecraft.resources.Identifier;

public interface DefaultedRegistry<T> extends Iterable<T> {
    Identifier getKey(T entry);
}
