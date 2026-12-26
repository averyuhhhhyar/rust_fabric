package dev.rustfabric.tests.mixin;

import dev.rustfabric.tests.InventoryTest;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

// Loaded only by the separate GameTest mod. The distributable JAR remains
// instrument-free. HelloWorld subscribes to exactly one event.
@Mixin(targets = "dev.rustfabric.hello_0world.NativeBridge", remap = false)
abstract class CountDispatch {
    @Inject(method = "fire", at = @At("HEAD"), require = 1)
    private static void count(CallbackInfoReturnable<Integer> result) {
        InventoryTest.observeDispatch();
    }

    @Inject(method = "fire", at = @At("RETURN"), require = 1)
    private static void finish(CallbackInfoReturnable<Integer> result) {
        InventoryTest.finishDispatch();
    }

    @Inject(method = "stackData", at = @At("HEAD"), require = 1)
    private static void snapshot(CallbackInfoReturnable<byte[]> result) {
        InventoryTest.observeSnapshot();
    }
}
