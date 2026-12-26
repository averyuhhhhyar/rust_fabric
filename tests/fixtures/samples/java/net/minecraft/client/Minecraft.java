package net.minecraft.client;

import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.client.player.LocalPlayer;

public final class Minecraft extends dev.rustfabric.samples.Projected.MinecraftBase {
    public LocalPlayer player;
    public ClientPacketListener connection = new ClientPacketListener();
    @Override public ClientPacketListener getConnection() { return connection; }
    public ClientLevel level = new ClientLevel();
}
