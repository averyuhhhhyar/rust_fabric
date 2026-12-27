package net.fabricmc.fabric.api.event.lifecycle.v1;

import net.fabricmc.fabric.api.event.Event;
import net.minecraft.server.MinecraftServer;

public final class ServerTickEvents {
    public interface StartTick { void onStartTick(MinecraftServer server); }
    public static final Event<StartTick> START_SERVER_TICK = new Event<>();
    public interface EndTick { void onEndTick(MinecraftServer server); }
    public static final Event<EndTick> END_SERVER_TICK = new Event<>();
}
