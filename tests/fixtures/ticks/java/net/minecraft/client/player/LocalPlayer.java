package net.minecraft.client.player;

import net.minecraft.core.BlockPos;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.level.ChunkPos;

public final class LocalPlayer {
    private final int id;
    private final Thread gameThread = Thread.currentThread();
    public final Inventory inventory = new Inventory();
    public boolean sneak, sprint, creative, spectator, water, ground = true;
    public int sneakReads, sprintReads;
    public Runnable onSprint, onBlock;
    public int blockReads, chunkReads;
    public BlockPos block = new BlockPos(0L);
    public ChunkPos chunk = new ChunkPos(0L);

    public LocalPlayer(int id) { this.id = id; }
    public int getId() {
        if (Thread.currentThread() != gameThread) throw new AssertionError("worker read player");
        return id;
    }
    public boolean isShiftKeyDown() { ++sneakReads; return sneak; }
    public boolean isSprinting() {
        ++sprintReads;
        var callback = onSprint;
        onSprint = null;
        if (callback != null) callback.run();
        return sprint;
    }
    public boolean isCreative() { return creative; }
    public boolean isSpectator() { return spectator; }
    public boolean isInWater() { return water; }
    public boolean onGround() { return ground; }
    public Inventory getInventory() { return inventory; }
    public BlockPos blockPosition() {
        ++blockReads;
        var callback = onBlock;
        onBlock = null;
        if (callback != null) callback.run();
        return block;
    }
    public ChunkPos chunkPosition() { ++chunkReads; return chunk; }
}
