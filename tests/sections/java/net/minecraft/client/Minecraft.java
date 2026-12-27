package net.minecraft.client;

import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.world.entity.Entity;

public final class Minecraft {
    private static final Minecraft CLIENT = new Minecraft();
    private final Thread owner = Thread.currentThread();
    public ClientLevel level;
    public Runnable beforeCamera = () -> {};

    public Entity getCameraEntity() {
        beforeCamera.run();
        return new Entity();
    }

    public static Minecraft getInstance() { return CLIENT; }
    public boolean isSameThread() { return Thread.currentThread() == owner; }
}
