package net.fabricmc.fabric.api.entity.event.v1;

import net.fabricmc.fabric.api.event.Event;

public final class ServerEntityLevelChangeEvents {
    public interface Change {
        void change(Object player, Object from, Object to);
    }
    public static final Event<Change> AFTER_PLAYER_CHANGE_LEVEL = new Event<>();
}
