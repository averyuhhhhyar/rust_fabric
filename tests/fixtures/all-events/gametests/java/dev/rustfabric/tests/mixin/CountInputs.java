package dev.rustfabric.tests.mixin;

import dev.rustfabric.tests.InputChecks;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

// Count the only Java-to-native dispatcher call site, never the invoker itself.
// An unexpected frame layout must fail this fixture rather than lose evidence.
@Mixin(targets = "dev.rustfabric.all_0events.NativeBridge", remap = false)
abstract class CountInputs {
    @Inject(method = "fire", require = 1, allow = 1, at = @At(value = "INVOKE",
            target = "Ldev/rustfabric/all_0events/NativeBridge;dispatch("
                    + "ILjava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;"
                    + "Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;JJJJ)I"))
    private static void dispatch(int id, Object first, Object b, Object c, Object d, Object e, Object f,
            long g, long h, long i, long j, CallbackInfoReturnable<Integer> result) {
        InputChecks.enter(id, first);
    }
}
