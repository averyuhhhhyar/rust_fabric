package net.minecraft.client.multiplayer;

import net.minecraft.client.Minecraft;
import net.minecraft.core.registries.Registries;

public final class ClientLevel {
    private final ClientChunkCache source = new ClientChunkCache(this);
    private final boolean sky;
    public Runnable beforeRead = () -> {};

    public ClientLevel(boolean sky) { this.sky = sky; }
    public boolean hasSkyLight() { return sky; }
    public ClientLevel dimensionType() { return this; }
    public ClientLevel registryAccess() { return this; }
    public ClientLevel lookupOrThrow(Registries key) { return this; }
    public int getId(int biome) { return biome; }
    public Runnable beforeHeight = () -> {};
    public int getMinSectionY() {
        beforeHeight.run();
        return sky ? -3 : -2;
    }
    public int getMaxSectionY() { return 0; }
    public int getSectionIndexFromSectionY(int y) { return y - getMinSectionY(); }

    public ClientChunkCache getChunkSource() {
        if (!Minecraft.getInstance().isSameThread()) throw new AssertionError("Worker read the level");
        return source;
    }
}
