package dev.rustfabric.tests;

import java.util.List;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.ConversionParams;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntityTypes;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.material.Fluids;
import net.minecraft.world.level.portal.TeleportTransition;
import net.minecraft.world.phys.Vec3;

/** Only the disposable integrated test world is used. No synthetic event invokers. */
final class TransitionChecks {
    static void run(ClientGameTestContext context, TestSingleplayerContext world) {
        var server = world.getServer();
        System.out.println("RUST_FABRIC_TRANSITIONS_BEGIN");
        server.runOnServer(TransitionChecks::spread);
        var reload = server.computeOnServer(game ->
                game.reloadResources(List.copyOf(game.getPackRepository().getSelectedIds())));
        context.waitFor(client -> reload.isDone(), 600);
        if (reload.isCompletedExceptionally()) throw new AssertionError("Data-pack reload failed");
        var back = server.computeOnServer(TransitionChecks::convertAndTravel);
        context.waitFor(client -> client.level != null && client.level.dimension() == Level.NETHER, 600);
        world.getConnection().waitForChunksRender();
        server.runOnServer(game -> {
            var actor = player(game);
            if (actor.level().dimension() != Level.NETHER || actor.teleport(move(game.overworld(), back)) != actor) {
                throw new AssertionError("Return from Nether");
            }
        });
        context.waitFor(client -> client.level != null && client.level.dimension() == Level.OVERWORLD, 600);
        world.getConnection().waitForChunksRender();
        var id = server.computeOnServer(game -> {
            var actor = player(game);
            if (actor.level() != game.overworld()) throw new AssertionError("Incorrect dimension");
            actor.kill(actor.level());
            if (!actor.isDeadOrDying()) throw new AssertionError("Expected death");
            return actor.getUUID();
        });
        context.waitFor(client -> client.player != null && client.player.isDeadOrDying(), 200);
        context.runOnClient(client -> client.player.respawn());
        context.waitFor(client -> client.player != null && client.player.isAlive(), 400);
        world.getConnection().waitForChunksRender();
        server.runOnServer(game -> {
            var restored = player(game);
            if (!restored.isAlive() || !id.equals(restored.getUUID()) || restored.connection.player != restored) {
                throw new AssertionError("Incorrect player after respawn");
            }
        });
        System.out.println("RUST_FABRIC_TRANSITIONS_END");
    }

    private static ServerPlayer player(MinecraftServer game) {
        if (!game.isSameThread()) throw new AssertionError("Server thread required");
        return game.getPlayerList().getPlayers().getFirst();
    }

    private static void spread(MinecraftServer game) {
        var actor = player(game);
        var level = actor.level();
        var source = actor.blockPosition().above(7);
        var target = source.below();
        if (!level.isEmptyBlock(source) || !level.isEmptyBlock(target)) throw new AssertionError("Need free air");
        try {
            if (!level.setBlockAndUpdate(source, Blocks.WATER.defaultBlockState())) throw new AssertionError();
            var fluid = level.getFluidState(source);
            if (!fluid.isSourceOfType(Fluids.WATER)) throw new AssertionError("Missing source");
            fluid.tick(level, source, level.getBlockState(source));
            if (!level.getFluidState(target).isFalling()) throw new AssertionError("Downward flow failed");
        } finally {
            level.setBlockAndUpdate(source, Blocks.AIR.defaultBlockState());
            level.setBlockAndUpdate(target, Blocks.AIR.defaultBlockState());
        }
    }

    private static Vec3 convertAndTravel(MinecraftServer game) {
        var actor = player(game);
        var start = actor.position();
        var level = actor.level();
        var pig = EntityTypes.PIG.create(level, EntitySpawnReason.COMMAND);
        if (pig == null) throw new AssertionError("Failed to create pig");
        pig.snapTo(start.add(0, 3, 0));
        if (!level.addFreshEntity(pig)) throw new AssertionError("Failed to spawn pig");
        var cow = pig.convertTo(EntityTypes.COW, ConversionParams.single(pig, false, false), mob -> mob.setNoAi(true));
        if (cow == null || !pig.isRemoved() || level.getEntity(cow.getId()) != cow) {
            throw new AssertionError("Mob conversion failed");
        }
        var nether = game.getLevel(Level.NETHER);
        if (nether == null) throw new AssertionError("No Nether");
        var destination = new Vec3(0.5, 129, 0.5);
        var moved = cow.teleport(move(nether, destination));
        if (moved == null || moved.level() != nether || !cow.isRemoved()) throw new AssertionError("Cow transfer");
        moved.discard();
        if (actor.teleport(move(nether, destination)) != actor) throw new AssertionError("Player transfer");
        return start;
    }

    private static TeleportTransition move(ServerLevel level, Vec3 target) {
        return new TeleportTransition(level, target, Vec3.ZERO, 0, 0, TeleportTransition.PLACE_PORTAL_TICKET);
    }
}
