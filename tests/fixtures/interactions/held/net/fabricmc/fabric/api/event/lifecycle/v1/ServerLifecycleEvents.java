package net.fabricmc.fabric.api.event.lifecycle.v1;

import net.fabricmc.fabric.api.event.Event;
import net.minecraft.server.MinecraftServer;

public final class ServerLifecycleEvents {
    public interface Stop {
        void stopped(MinecraftServer server);
    }
    public interface Reload {
        void end(MinecraftServer server, Object manager, boolean success);
    }
    public static final Event<Stop> SERVER_STOPPED = new Event<>();
    public static final Event<Reload> END_DATA_PACK_RELOAD = new Event<>();
}
