package net.minecraft.client.player;

import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.phys.Vec3;

public final class LocalPlayer extends dev.rustfabric.samples.Projected.LocalPlayerBase {
    private final Thread owner = Thread.currentThread();
    private final int id;
    private int value;
    public final Inventory inventory = new Inventory();
    public boolean sneak, sprint, creative, ground;
    public int positions, velocities, health, inventories;
    public Vec3 point, motion;
    public Runnable onPosition, onId, onVelocity, onInventory, onHealth;
    public float healthPoints;

    public LocalPlayer(int id) {
        this.id = id;
        update(id);
    }

    public void update(int value) {
        this.value = value;
        healthPoints = value * 0.25f;
        inventory.stack.count = value;
    }

    private void checkThread() {
        if (Thread.currentThread() != owner) throw new AssertionError("Invalid live player access");
    }

    public boolean isShiftKeyDown() { return sneak; }
    public boolean isSprinting() { return sprint; }
    public boolean onGround() { return ground; }
    public boolean isCreative() { return creative; }

    public int getId() {
        checkThread();
        var callback = onId;
        onId = null;
        if (callback != null) callback.run();
        return id;
    }

    public Vec3 position() {
        checkThread();
        ++positions;
        var result = point == null ? new Vec3(value, -0.0, value + 0.25) : point;
        var callback = onPosition;
        onPosition = null;
        if (callback != null) callback.run();
        return result;
    }

    public Vec3 getDeltaMovement() {
        checkThread();
        ++velocities;
        var callback = onVelocity;
        onVelocity = null;
        if (callback != null) callback.run();
        return motion == null ? new Vec3(value + 100.0, -2.5, Double.MIN_VALUE) : motion;
    }

    public float getHealth() {
        checkThread();
        ++health;
        float result = healthPoints;
        var callback = onHealth;
        onHealth = null;
        if (callback != null) callback.run();
        return result;
    }

    public Inventory getInventory() {
        checkThread();
        ++inventories;
        var callback = onInventory;
        onInventory = null;
        if (callback != null) callback.run();
        return inventory;
    }
}
