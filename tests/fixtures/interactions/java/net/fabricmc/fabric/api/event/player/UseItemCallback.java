package net.fabricmc.fabric.api.event.player;

import net.fabricmc.fabric.api.event.Event;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;

public interface UseItemCallback {
    Event<UseItemCallback> EVENT = new Event<>();
    InteractionResult interact(Player player, Level level, InteractionHand hand);
}
