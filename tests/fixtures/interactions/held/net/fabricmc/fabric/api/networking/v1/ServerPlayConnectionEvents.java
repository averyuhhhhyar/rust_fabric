package net.fabricmc.fabric.api.networking.v1;

import net.fabricmc.fabric.api.event.Event;

public final class ServerPlayConnectionEvents {
    public interface Disconnect {
        void disconnect(Object listener, Object server);
    }
    public static final Event<Disconnect> DISCONNECT = new Event<>();
}
