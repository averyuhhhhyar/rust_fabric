package net.fabricmc.fabric.api.client.event.lifecycle.v1;

import net.fabricmc.fabric.api.event.Event;
import net.minecraft.client.Minecraft;

public final class ClientLifecycleEvents {
    public interface ClientStopping { void onClientStopping(Minecraft client); }
    public static final Event<ClientStopping> CLIENT_STOPPING = new Event<>();
}
