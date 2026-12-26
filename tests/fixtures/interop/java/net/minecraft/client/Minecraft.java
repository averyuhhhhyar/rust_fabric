package net.minecraft.client;

import net.minecraft.client.gui.Gui;
import net.minecraft.client.player.LocalPlayer;

public final class Minecraft {
    public LocalPlayer player;
    public Gui gui;
    // The full-API control eagerly resolves every ID on this class.
    public net.minecraft.client.multiplayer.ClientLevel level;
    public long getFrameTimeNs() { throw new AssertionError("Unused getter"); }
    public net.minecraft.client.multiplayer.ClientPacketListener getConnection() {
        throw new AssertionError("Unused getter");
    }
    public net.minecraft.client.server.IntegratedServer getSingleplayerServer() {
        throw new AssertionError("Unused getter");
    }
    public boolean fail;
    public int reads;
    public Runnable onRead;
    private final Thread owner = Thread.currentThread();
    public int getFps() { return 60; }
    public boolean isPaused() { return false; }
    public boolean hasSingleplayerServer() {
        if (Thread.currentThread() != owner) throw new AssertionError("Accessed Minecraft from a worker");
        reads++;
        if (onRead != null) onRead.run();
        if (fail) throw new IllegalStateException("deliberate Java failure");
        return false;
    }
}
