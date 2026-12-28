package dev.rustfabric.tests;

import java.util.concurrent.atomic.AtomicInteger;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.event.player.PlayerBlockBreakEvents;
import net.minecraft.commands.arguments.EntityAnchorArgument;
import net.minecraft.core.BlockPos;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.effect.MobEffects;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntityTypes;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;

/** Exercise actual integrated-server operations and observe the paired client's state. */
final class WorldChecks {
    private static final ThreadLocal<BlockPos> CANCEL = new ThreadLocal<>();
    private static final AtomicInteger OUTLINES = new AtomicInteger();
    private static final AtomicInteger DROPS = new AtomicInteger();

    static void enter(int id) {
        if (id == 165) OUTLINES.incrementAndGet();
        if (id == 31) DROPS.incrementAndGet();
    }

    private static void verifyView(ClientGameTestContext context, TestSingleplayerContext world, BlockPos pos) {
        var server = world.getServer();
        server.runOnServer(game -> player(game).lookAt(EntityAnchorArgument.Anchor.EYES, Vec3.atCenterOf(pos)));
        context.waitFor(client -> client.hitResult instanceof BlockHitResult hit
                && hit.getType() == HitResult.Type.BLOCK && hit.getBlockPos().equals(pos), 200);
        int before = OUTLINES.get();
        context.waitFor(client -> OUTLINES.get() > before, 200);

        // The fixture's radius is five. Shrink it only on this disposable server.
        // The normal chunk tracker sends forget packets for the outer ring.
        int drops = DROPS.get();
        server.runOnServer(game -> {
            var players = game.getPlayerList();
            int previous = players.getViewDistance();
            if (previous <= 2) throw new AssertionError("Need distant chunks");
            try {
                players.setViewDistance(2);
            } finally {
                players.setViewDistance(previous);
            }
        });
        context.waitFor(client -> DROPS.get() > drops, 200);
        System.out.println("RUST_FABRIC_VIEW_OK");
    }

    private static ServerPlayer player(MinecraftServer server) {
        if (!server.isSameThread()) throw new AssertionError("Expected server thread");
        return server.getPlayerList().getPlayers().getFirst();
    }

    private static LivingEntity tracked(MinecraftServer server, int id) {
        var entity = player(server).level().getEntity(id);
        if (!(entity instanceof LivingEntity living) || entity.getType() != EntityTypes.PIG) {
            throw new AssertionError("Missing tracked pig");
        }
        return living;
    }

    static void run(ClientGameTestContext context, TestSingleplayerContext world) {
        var server = world.getServer();
        System.out.println("RUST_FABRIC_WORLD_BEGIN");
        int id = server.computeOnServer(game -> {
            var actor = player(game);
            var level = actor.level();
            var pig = EntityTypes.PIG.create(level, EntitySpawnReason.COMMAND);
            if (pig == null) throw new AssertionError("Missing pig type");
            pig.setNoAi(true);
            pig.setNoGravity(true);
            pig.snapTo(actor.position().add(2, 2, 0));
            if (!level.addFreshEntity(pig)) throw new AssertionError("Spawn failed");
            return pig.getId();
        });
        context.waitFor(game -> game.level.getEntity(id) instanceof LivingEntity, 200);
        server.runOnServer(game -> {
            var pig = tracked(game, id);
            pig.setItemSlot(EquipmentSlot.HEAD, new ItemStack(Items.LEATHER_HELMET));
            if (!pig.addEffect(new MobEffectInstance(MobEffects.GLOWING, 1200))
                    || !pig.hasEffect(MobEffects.GLOWING) || !pig.removeEffect(MobEffects.GLOWING)
                    || pig.hasEffect(MobEffects.GLOWING)) throw new AssertionError("Effect not applied and removed");
            float health = pig.getHealth();
            var actor = player(game);
            if (!pig.hurtServer(actor.level(), actor.damageSources().playerAttack(actor), 2)
                    || !pig.isAlive() || pig.getHealth() >= health) throw new AssertionError("Nonlethal damage");
        });
        context.waitFor(game -> game.level.getEntity(id) instanceof LivingEntity mob
                && mob.getItemBySlot(EquipmentSlot.HEAD).is(Items.LEATHER_HELMET), 200);
        var pos = server.computeOnServer(game -> {
            var actor = player(game);
            var level = actor.level();
            var at = actor.blockPosition().above(3);
            if (!level.getBlockState(at).isAir() || !level.setBlockAndUpdate(at, Blocks.CHEST.defaultBlockState())) {
                throw new AssertionError("Chest setup");
            }
            return at;
        });
        context.waitFor(game -> game.level.getBlockEntity(pos) != null, 200);
        verifyView(context, world, pos);
        server.runOnServer(game -> {
            var actor = player(game);
            var level = actor.level();
            PlayerBlockBreakEvents.BEFORE.register((worldView, user, target, state, entity) ->
                    !target.equals(CANCEL.get()));
            CANCEL.set(pos);
            try {
                if (actor.gameMode.destroyBlock(pos) || !level.getBlockState(pos).is(Blocks.CHEST)) {
                    throw new AssertionError("Break veto ignored");
                }
            } finally {
                CANCEL.remove();
            }
            if (!actor.gameMode.destroyBlock(pos) || !level.getBlockState(pos).isAir()) {
                throw new AssertionError("Allowed break failed");
            }
            var pig = tracked(game, id);
            if (!pig.hurtServer(level, actor.damageSources().playerAttack(actor), 1000) || pig.isAlive()) {
                throw new AssertionError("Lethal damage");
            }
        });
        context.waitFor(game -> game.level.getBlockEntity(pos) == null && game.level.getEntity(id) == null, 200);
        System.out.println("RUST_FABRIC_WORLD_END");
    }
}
