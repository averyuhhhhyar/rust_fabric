package net.fabricmc.fabric.api.event.lifecycle.v1;

import net.fabricmc.fabric.api.event.Event;
import net.minecraft.server.MinecraftServer;

// The full bridge installs both chat decoration observers during initialization.
public final class ServerLifecycleEvents {
    public interface ServerStarted {
        void onServerStarted(MinecraftServer server);
    }
    public interface ServerStopped {
        void onServerStopped(MinecraftServer server);
    }

    public static final Event<ServerStarted> SERVER_STARTED = new Event<>();
    public static final Event<ServerStopped> SERVER_STOPPED = new Event<>();
}
