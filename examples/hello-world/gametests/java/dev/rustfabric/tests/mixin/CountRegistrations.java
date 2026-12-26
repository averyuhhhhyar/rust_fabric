package dev.rustfabric.tests.mixin;

import dev.rustfabric.tests.InventoryTest;
import java.lang.foreign.MemorySegment;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Pseudo;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

// Unfiltered mods omit this helper. Count each control downcall separately
// from the end-of-tick dispatch and plain native-memory reads.
@Pseudo
@Mixin(targets = "dev.rustfabric.hello_0world.NativeBridge$Registrations", remap = false)
abstract class CountRegistrations {
    @Inject(method = "counts", at = @At("HEAD"), require = 1)
    private static void publication(CallbackInfoReturnable<MemorySegment> result) {
        InventoryTest.observeRegistrationCall();
    }

    @Inject(method = "read", at = @At("HEAD"), require = 1)
    private static void groups(CallbackInfoReturnable<int[]> result) {
        InventoryTest.observeRegistrationCall();
    }
}
