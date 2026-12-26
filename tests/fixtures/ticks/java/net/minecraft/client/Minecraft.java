package net.minecraft.client;

import net.minecraft.client.gui.Gui;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.player.LocalPlayer;

public final class Minecraft {
    public final Gui gui = new Gui();
    public ClientLevel level = new ClientLevel();
    public LocalPlayer player = new LocalPlayer(7);
    public boolean singleplayer = true, focused = true;
    public Runnable onRead;
    public int reads;
    private final Thread gameThread = Thread.currentThread();

    public boolean isWindowActive() { return focused; }
    public boolean hasSingleplayerServer() {
        if (Thread.currentThread() != gameThread) throw new AssertionError("worker read client");
        ++reads;
        if (onRead != null) onRead.run();
        return singleplayer;
    }
}
