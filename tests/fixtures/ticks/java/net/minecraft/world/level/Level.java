package net.minecraft.world.level;

import net.minecraft.resources.ResourceKey;

public class Level {
    public static final ResourceKey<Level> OVERWORLD = new ResourceKey<>();
    public static final ResourceKey<Level> NETHER = new ResourceKey<>();
    public ResourceKey<Level> key = OVERWORLD;
    public int reads;
    public Runnable onDimension;
    public ResourceKey<Level> dimension() {
        ++reads;
        var entry = key;
        var callback = onDimension;
        onDimension = null;
        if (callback != null) callback.run();
        return entry;
    }
}
