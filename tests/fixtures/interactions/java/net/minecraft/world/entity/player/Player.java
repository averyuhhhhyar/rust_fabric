package net.minecraft.world.entity.player;

import net.minecraft.world.InteractionHand;

public class Player {
    public int reads;
    public Object item;
    public Runnable onRead;

    public Player getItemInHand(InteractionHand hand) {
        if (hand != InteractionHand.MAIN_HAND) throw new AssertionError("Wrong hand");
        ++reads;
        var run = onRead;
        onRead = null;
        if (run != null) run.run();
        return this;
    }

    public Object getItem() { return item; }
    public boolean isEmpty() { return item == null; }
}
