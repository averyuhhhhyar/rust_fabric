package net.fabricmc.fabric.api.client.networking.v1;

import net.fabricmc.fabric.api.event.Event;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientPacketListener;

public final class ClientPlayConnectionEvents {
    public interface Join {
        void onPlayReady(ClientPacketListener handler, Object sender, Minecraft client);
    }
    public static final Event<Join> JOIN = new Event<>();
    public interface Disconnect {
        void onPlayDisconnect(ClientPacketListener handler, Minecraft client);
    }
    public static final Event<Disconnect> DISCONNECT = new Event<>();
}
