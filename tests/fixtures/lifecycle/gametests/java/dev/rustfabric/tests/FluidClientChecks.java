package dev.rustfabric.tests;

import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.transfer.v1.fluid.FluidStorage;
import net.fabricmc.fabric.api.transfer.v1.fluid.FluidVariant;
import net.fabricmc.fabric.api.transfer.v1.transaction.Transaction;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.world.item.BucketItem;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.client.Minecraft;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.level.material.FlowingFluid;
import net.minecraft.world.level.material.Fluids;

final class FluidClientChecks {
    private static final Identifier ID = Identifier.parse("rustfabric_lifecycle:nectar");
    private static final long STORED = 53721;

    private static FlowingFluid liquid() {
        return (FlowingFluid) BuiltInRegistries.FLUID.getOptional(ID).orElseThrow();
    }

    private static boolean flows(Level level, BlockPos source) {
        var fluid = liquid();
        return level.getFluidState(source) == fluid.getSource()
            && level.getFluidState(source.east()) == fluid.getFlowing(6);
    }

    // Retain coordinates only. The level, block entity, storage provider and
    // client models must all be looked up again after reopening the save.
    record SavedLiquid(BlockPos source) {
        void verify(ClientGameTestContext context, TestSingleplayerContext world) {
            context.waitFor(client -> flows(client.level, source), 400);
            world.getServer().runOnServer(server -> {
                var level = server.getPlayerList().getPlayers().getFirst().level();
                var tank = FluidStorage.SIDED.find(level, source.below(), Direction.UP);
                if (!flows(level, source) || tank == null) throw new AssertionError("Missing saved liquid");
                var view = tank.iterator().next();
                if (!view.getResource().equals(FluidVariant.of(liquid())) || view.getAmount() != STORED) {
                    throw new AssertionError("Wrong liquid variant or saved droplet count");
                }
            });
        }
    }

    private static BlockPos findSpace(Level level, BlockPos origin) {
        // Isolated test world only. Do not replace even a single non-air block.
        for (int height = 6; height <= 30; height += 3) {
            var center = origin.offset(4, height, 0);
            if (BlockPos.betweenClosedStream(center.offset(-1, -1, -1), center.offset(2, 0, 1))
                    .allMatch(pos -> level.isInValidBounds(pos) && level.isEmptyBlock(pos))) {
                return center;
            }
        }
        throw new AssertionError("No clear test volume for liquid synchronization");
    }

    static SavedLiquid place(ClientGameTestContext context, TestSingleplayerContext world) {
        var saved = world.getServer().computeOnServer(server -> {
            var player = server.getPlayerList().getPlayers().getFirst();
            var level = player.level();
            var center = findSpace(level, player.blockPosition());
            var casing = BuiltInRegistries.BLOCK.getOptional(
                Identifier.parse("rustfabric_lifecycle:beacon_brick")).orElseThrow();
            for (var pos : BlockPos.betweenClosed(center.offset(-1, -1, -1), center.offset(2, 0, 1))) {
                if (pos.equals(center) || pos.equals(center.east())) continue;
                var block = pos.equals(center.below()) ? casing : Blocks.GLASS;
                if (!level.setBlockAndUpdate(pos.immutable(), block.defaultBlockState())) {
                    throw new AssertionError("Could not enclose liquid test");
                }
            }
            var tank = FluidStorage.SIDED.find(level, center.below(), Direction.UP);
            try (var tx = Transaction.openOuter()) {
                if (tank == null || tank.insert(FluidVariant.of(liquid()), STORED, tx) != STORED) {
                    throw new AssertionError("Could not fill saved tank");
                }
                tx.commit();
            }
            var bucket = (BucketItem) BuiltInRegistries.ITEM.getOptional(ID.withSuffix("_bucket")).orElseThrow();
            if (!bucket.emptyContents(null, level, center, null)) throw new AssertionError("Bucket placement failed");
            return new SavedLiquid(center);
        });
        // Wait for ordinary server flow ticks and client block packets before
        // reloading resources. Do not manually tick the client or force packets.
        saved.verify(context, world);
        return saved;
    }

    static void afterReload(Minecraft client) {
        var fluid = liquid();
        var manager = client.getModelManager();
        var models = manager.getFluidStateModelSet();
        var source = models.get(fluid.getSource());
        var water = models.get(Fluids.WATER.getSource());
        if (source == water || source != models.get(fluid.getFlowing(6))
                || source.stillMaterial().sprite() != water.stillMaterial().sprite()
                || source.flowingMaterial().sprite() != water.flowingMaterial().sprite()
                || source.tintSource() == null
                || source.tintSource().color(fluid.getSource().createLegacyBlock()) != 0xffffaa33) {
            throw new AssertionError("Source and flowing models must resolve both sprites with the declared tint");
        }
        var bucket = Identifier.parse("rustfabric_lifecycle:nectar_bucket");
        if (manager.getItemModel(bucket) == manager.getItemModel(Identifier.parse("rustfabric_lifecycle:missing"))) {
            throw new AssertionError("Missing bucket model");
        }
    }
}
