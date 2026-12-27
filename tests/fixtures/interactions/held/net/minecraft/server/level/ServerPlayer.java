package net.minecraft.server.level;

public final class ServerPlayer extends net.minecraft.world.entity.player.Player {
    public Object connection = new Object();
    public net.minecraft.world.level.Level world;
    public Runnable onLevel;

    public net.minecraft.world.level.Level level() {
        var callback = onLevel;
        onLevel = null;
        if (callback != null) callback.run();
        return world;
    }
}
