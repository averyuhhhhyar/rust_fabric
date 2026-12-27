package net.minecraft.client;

import net.minecraft.client.multiplayer.ClientLevel;

public final class Minecraft {
    private static final Minecraft CLIENT = new Minecraft();
    private final Thread owner = Thread.currentThread();
    public ClientLevel level;

    public static Minecraft getInstance() { return CLIENT; }
    public boolean isSameThread() { return Thread.currentThread() == owner; }
}
