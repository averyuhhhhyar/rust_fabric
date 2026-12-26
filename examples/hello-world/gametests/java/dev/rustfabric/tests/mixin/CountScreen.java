package dev.rustfabric.tests.mixin;

import dev.rustfabric.tests.InventoryTest;
import net.minecraft.client.gui.Gui;
import net.minecraft.client.gui.screens.Screen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(Gui.class)
abstract class CountScreen {
    @Inject(method = "screen", at = @At("HEAD"), require = 1)
    private void count(CallbackInfoReturnable<Screen> result) {
        InventoryTest.observeScreenRead();
    }
}
