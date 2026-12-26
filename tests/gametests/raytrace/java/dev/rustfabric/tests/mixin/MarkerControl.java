package dev.rustfabric.tests.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import com.mojang.renderpearl.backend.vulkan.VulkanFeatureSets;
import com.mojang.renderpearl.backend.vulkan.init.FeatureSet;
import java.util.HashSet;
import java.util.Set;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/** Test-only control for RenderPearl's overlapping AMD diagnostic marker writes. */
@Mixin(VulkanFeatureSets.class)
abstract class MarkerControl {
    @ModifyReturnValue(method = "optionalFeatureSets()Ljava/util/Set;", at = @At("RETURN"))
    private static Set<FeatureSet> rustfabric$control(Set<FeatureSet> original) {
        if (!Boolean.getBoolean("rustfabric.tests.noAmdMarkers")) return original;
        var features = new HashSet<>(original);
        features.remove(VulkanFeatureSets.AMD_BUFFER_MARKER_FEATURESET);
        System.out.println("RT_TEST_CONTROL no AMD checkpoints");
        return features;
    }
}
