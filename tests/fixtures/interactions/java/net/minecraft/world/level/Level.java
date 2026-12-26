package net.minecraft.world.level;

public final class Level {
    private final boolean client;
    public int reads;
    public Runnable onRead;

    public Level(boolean client) { this.client = client; }

    public boolean isClientSide() {
        ++reads;
        var callback = onRead;
        onRead = null;
        if (callback != null) callback.run();
        return client;
    }
}
