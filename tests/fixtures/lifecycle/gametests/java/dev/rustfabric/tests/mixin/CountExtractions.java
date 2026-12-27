package dev.rustfabric.tests.mixin;

import dev.rustfabric.tests.RenderChecks;
import net.fabricmc.fabric.api.client.rendering.v1.level.LevelExtractionContext;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

// Only the GameTest mod loads this observer. Match the selected frame layout
// and the native call site, so an ABI change cannot silently bypass the count.
@Mixin(targets = "dev.tests.rustfabric_1lifecycle.NativeBridge", remap = false)
abstract class CountExtractions {
    @Inject(method = "fire", require = 1, allow = 1, at = @At(value = "INVOKE",
            target = "Ldev/tests/rustfabric_1lifecycle/NativeBridge;dispatch("
                    + "ILjava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;"
                    + "Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;JJJJ)I"))
    private static void dispatch(int id, Object first, Object b, Object c, Object d, Object e, Object f,
            long g, long h, long i, long j, CallbackInfoReturnable<Integer> result) {
        // END_EXTRACTION is the fixture's only event carrying this context.
        if (first instanceof LevelExtractionContext) RenderChecks.onNativeExtraction();
    }
}
