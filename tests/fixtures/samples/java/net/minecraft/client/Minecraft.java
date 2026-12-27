package net.minecraft.client;

import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.client.player.LocalPlayer;

public final class Minecraft extends dev.rustfabric.samples.Projected.MinecraftBase {
    private final Thread owner = Thread.currentThread();
    public boolean isSameThread() { return Thread.currentThread() == owner; }
    public LocalPlayer player;
    public ClientPacketListener connection = new ClientPacketListener();
    public java.util.function.Supplier<ClientPacketListener> onConnection;
    @Override public ClientPacketListener getConnection() {
        var callback = onConnection;
        onConnection = null;
        return callback == null ? connection : callback.get();
    }
    public ClientLevel level = new ClientLevel();
}
