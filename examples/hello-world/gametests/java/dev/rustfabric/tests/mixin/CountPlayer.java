package dev.rustfabric.tests.mixin;

import dev.rustfabric.tests.InventoryTest;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.player.Inventory;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(Player.class)
abstract class CountPlayer {
    @Inject(method = "getInventory", at = @At("HEAD"), require = 1)
    private void count(CallbackInfoReturnable<Inventory> result) {
        InventoryTest.observePlayerRead();
    }
}
