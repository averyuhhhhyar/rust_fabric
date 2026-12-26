package net.minecraft.server.level;

public final class ServerPlayer extends net.minecraft.world.entity.player.Player {
    public Object connection = new Object();
    public net.minecraft.world.level.Level world;

    public net.minecraft.world.level.Level level() {
        return world;
    }
}
