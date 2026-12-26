package net.minecraft.server;

// Deliberately indistinguishable by value. Event state must use identity.
public final class MinecraftServer {
    @Override public boolean equals(Object other) { return other instanceof MinecraftServer; }
    @Override public int hashCode() { return 1; }
}
