package dev.rustfabric.tests.mixin;

import net.minecraft.client.renderer.CloudRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/** Hold cloud drift still across GameTest screenshots at the normal graphics preset. */
@Mixin(CloudRenderer.class)
abstract class CloudControl {
    @Unique
    private static final String PREPARE =
        "prepare(ILnet/minecraft/client/CloudStatus;FILnet/minecraft/world/phys/Vec3;JF)V";

    @ModifyVariable(method = PREPARE, at = @At("HEAD"), argsOnly = true, ordinal = 0)
    private long rustfabric$cloudTicks(long ticks) {
        return 0L;
    }

    // The first float is the cloud height. Only the second advances animation.
    @ModifyVariable(method = PREPARE, at = @At("HEAD"), argsOnly = true, ordinal = 1)
    private float rustfabric$cloudPartialTicks(float partialTicks) {
        return 0.0F;
    }
}
