package dev.rustfabric.tests.mixin;

import dev.rustfabric.tests.FluidProviderChecks;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(targets = "dev.tests.rustfabric_1lifecycle.NativeBridge", remap = false)
abstract class CountFluidProviders {
    @Inject(method = "fire", require = 1, allow = 1, at = @At(value = "INVOKE",
            target = "Ldev/tests/rustfabric_1lifecycle/NativeBridge;dispatch("
                    + "ILjava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;"
                    + "Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;JJJJ)I"))
    private static void dispatch(int id, Object first, Object b, Object c, Object d, Object e, Object f,
            long g, long h, long i, long j, CallbackInfoReturnable<Integer> result) {
        if (first instanceof String && b instanceof int[][]) FluidProviderChecks.onFluidProvider();
    }
}
