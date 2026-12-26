package net.minecraft.world.entity.player;

public final class Inventory {
    public int slot, reads;
    public Runnable onRead;

    public int getSelectedSlot() {
        ++reads;
        int result = slot;
        var callback = onRead;
        onRead = null;
        if (callback != null) callback.run();
        return result;
    }
}
