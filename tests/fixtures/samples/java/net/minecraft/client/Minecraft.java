package net.minecraft.client;

import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.player.LocalPlayer;

public final class Minecraft extends dev.rustfabric.samples.Projected.MinecraftBase {
    public LocalPlayer player;
    public ClientLevel level = new ClientLevel();
}
