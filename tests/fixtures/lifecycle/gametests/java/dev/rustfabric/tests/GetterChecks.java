package dev.rustfabric.tests;

import net.fabricmc.fabric.api.blockgetter.v2.FabricBlockGetter;
import net.minecraft.core.BlockPos;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.entity.BlockEntity;

final class GetterChecks {
    static Integer observe(ServerLevel level, BlockPos pos, BlockEntity placed, int expected) {
        var view = (FabricBlockGetter) (Object) level;
        if (!view.hasBiomes() || !level.getBiome(pos).equals(view.getBiomeFabric(pos))) {
            throw new AssertionError("Fabric biome mismatch");
        }
        Object snapshot = view.getBlockEntityRenderData(pos);
        if (!(snapshot instanceof Integer value) || value != expected) {
            throw new AssertionError("Unexpected render data " + snapshot + " expected " + expected);
        }
        var tag = placed.getUpdateTag(level.registryAccess());
        if (tag.size() != 1 || tag.getInt("RustFabricRender").orElseThrow() != expected
                || placed.getUpdatePacket() == null) {
            throw new AssertionError("Render update must contain only the public integer");
        }
        return value;
    }

    static void removed(ServerLevel level, BlockPos pos, Integer previous) {
        if (previous != -1 || ((FabricBlockGetter) (Object) level).getBlockEntityRenderData(pos) != null) {
            throw new AssertionError("Snapshot changed or survived removal in the getter");
        }
    }
}
