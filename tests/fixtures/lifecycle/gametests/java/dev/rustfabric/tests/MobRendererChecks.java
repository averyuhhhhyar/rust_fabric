package dev.rustfabric.tests;

import com.mojang.blaze3d.vertex.PoseStack;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.client.renderer.SubmitNodeStorage;
import net.minecraft.client.renderer.state.level.CameraRenderState;
import dev.tests.rustfabric_1lifecycle.ContentMobs;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.entity.MobRenderer;
import net.minecraft.client.renderer.entity.state.LivingEntityRenderState;
import net.minecraft.resources.Identifier;
import net.minecraft.world.entity.EntitySpawnReason;

final class MobRendererChecks {
    // The dispatcher erases the relation between entity and render-state types.
    @SuppressWarnings("unchecked")
    static void run(Minecraft client) {
        for (var path : new String[]{"items/gem.json", "models/item/gem.json", "items/plain.json",
                "lang/fr_fr.json", "lang/en_us.json"}) {
            if (client.getResourceManager().getResource(Identifier.parse("rustfabric_lifecycle:" + path)).isEmpty()) {
                throw new AssertionError("Missing resource " + path);
            }
        }
        if (client.getResourceManager().getResource(Identifier.parse("rustfabric_lifecycle:items/unreachable.json")).isPresent()) {
            throw new AssertionError("Unused item definition");
        }
        var type = ContentMobs.type(Identifier.parse("rustfabric_lifecycle:glider"));
        var actor = type.create(client.level, EntitySpawnReason.LOAD);
        if (actor == null || actor.getRustData() != 0) throw new AssertionError("Client mob creation");
        // A detached client entity never receives the spawn packet that assigns its ID.
        actor.setId(Integer.MAX_VALUE);
        var live = client.getEntityRenderDispatcher().getRenderer(actor);
        if (!(live instanceof MobRenderer<?, ?, ?>)) throw new AssertionError("Client mob renderer");
        check((MobRenderer<ContentMobs.Actor, ? extends LivingEntityRenderState, ?>) live, actor);
    }

    static java.util.UUID trackAndReload(ClientGameTestContext context, TestSingleplayerContext world) {
        var server = world.getServer();
        int id = server.computeOnServer(game -> {
            var player = game.getPlayerList().getPlayers().getFirst();
            var level = player.level();
            var type = ContentMobs.type(Identifier.parse("rustfabric_lifecycle:glider"));
            var actor = type.create(level, EntitySpawnReason.COMMAND);
            if (actor == null || actor.getRustData() != ~actor.getId()) throw new AssertionError("Server factory");
            actor.snapTo(player.position().add(2, 2, 0));
            actor.setNoAi(true);
            actor.setNoGravity(true);
            if (!level.addFreshEntity(actor)) throw new AssertionError("Add tracked mob");
            return actor.getId();
        });
        context.waitFor(client -> client.level.getEntity(id) instanceof ContentMobs.Actor actor
            && actor.getRustData() == ~id, 200);
        server.runOnServer(game -> {
            var actor = (ContentMobs.Actor) game.getPlayerList().getPlayers().getFirst().level().getEntity(id);
            actor.setRustData(2);
        });
        context.waitFor(client -> client.level.getEntity(id) instanceof ContentMobs.Actor actor
            && actor.getRustData() == 2, 200);
        var before = context.computeOnClient(client ->
            client.getEntityRenderDispatcher().getRenderer(client.level.getEntity(id)));
        var reload = context.computeOnClient(Minecraft::reloadResourcePacks);
        context.waitFor(client -> reload.isDone(), 1200);
        reload.join();
        context.runOnClient(client -> {
            var actor = (ContentMobs.Actor) client.level.getEntity(id);
            if (actor.getRustData() != 2 || client.getEntityRenderDispatcher().getRenderer(actor) == before) {
                throw new AssertionError("Reload must rebuild the renderer and retain tracked state");
            }
            liveRenderer(client, actor);
            run(client);
        });
        // Keep the same actor through a complete world save. A numeric entity
        // ID can change between servers, so retain only its persistent UUID.
        return context.computeOnClient(client -> client.level.getEntity(id).getUUID());
    }

    @SuppressWarnings("unchecked")
    private static void liveRenderer(Minecraft client, ContentMobs.Actor actor) {
        var dispatched = client.getEntityRenderDispatcher().getRenderer(actor);
        if (!(dispatched instanceof MobRenderer<?, ?, ?>)) throw new AssertionError("Missing tracked renderer");
        trackedLayer((MobRenderer<ContentMobs.Actor, ? extends LivingEntityRenderState, ?>) dispatched, actor);
    }

    private static <S extends LivingEntityRenderState> void trackedLayer(
            MobRenderer<ContentMobs.Actor, S, ?> renderer, ContentMobs.Actor actor) {
        var state = renderer.createRenderState(actor, 0);
        if (actor.getRustData() != 2 || !layer(renderer, state)
                || !renderer.getTextureLocation(state).equals(Identifier.parse("minecraft:textures/entity/slime/slime.png"))) {
            throw new AssertionError("Restored mob lost its tracked layer or texture");
        }
    }

    static void reconnected(ClientGameTestContext context, TestSingleplayerContext world, java.util.UUID id) {
        context.waitFor(client -> client.level.getEntity(id) instanceof ContentMobs.Actor actor
            && actor.getRustData() == 2, 400);
        context.runOnClient(client -> {
            var actor = (ContentMobs.Actor) client.level.getEntity(id);
            liveRenderer(client, actor);
            run(client);
        });
        world.getServer().runOnServer(game -> {
            var level = game.getPlayerList().getPlayers().getFirst().level();
            if (!(level.getEntity(id) instanceof ContentMobs.Actor actor) || actor.getRustData() != 2
                    || !actor.isPersistenceRequired()) {
                throw new AssertionError("Saved server actor missing after reconnect");
            }
            actor.discard();
        });
        context.waitFor(client -> client.level.getEntity(id) == null, 200);
    }

    private static <S extends LivingEntityRenderState> boolean layer(MobRenderer<ContentMobs.Actor, S, ?> renderer,
                                                                     S state) {
        var collector = new SubmitNodeStorage();
        renderer.submit(state, new PoseStack(), collector, new CameraRenderState());
        return !collector.order(1).solid.isEmpty();
    }

    private static <S extends LivingEntityRenderState> void check(
            MobRenderer<ContentMobs.Actor, S, ?> renderer, ContentMobs.Actor actor) {
        var state = renderer.createRenderState(actor, 0);
        var slime = Identifier.parse("minecraft:textures/entity/slime/slime.png");
        var magma = Identifier.parse("minecraft:textures/entity/slime/magmacube.png");
        if (!renderer.getTextureLocation(state).equals(slime)) throw new AssertionError("Default texture");
        if (layer(renderer, state)) throw new AssertionError("Unexpected masked layer");
        actor.setRustData(1);
        renderer.extractRenderState(actor, state, 0);
        if (!renderer.getTextureLocation(state).equals(magma)) throw new AssertionError("Variant texture");
        actor.setRustData(2);
        renderer.extractRenderState(actor, state, 0);
        if (!renderer.getTextureLocation(state).equals(slime)) throw new AssertionError("Reused render state");
        if (!layer(renderer, state)) throw new AssertionError("Missing masked layer");
        actor.tickCount = 9;
        actor.walkAnimation.update(1, 1, 1);
        renderer.extractRenderState(actor, state, 1);
        var model = renderer.getModel();
        model.setupAnim(state);
        var body = model.root().getChild("body");
        if (Math.abs(body.y - 20) > 1.0e-4) throw new AssertionError("Peak bob offset");
        // One radian into the walk cycle, at full speed and 15 degrees of maximum roll.
        if (Math.abs(body.zRot - 0.2202966) > 1.0e-4) throw new AssertionError("Walking pose");
        actor.walkAnimation.stop();
        actor.tickCount = 20;
        actor.setRustData(0);
        renderer.extractRenderState(actor, state, 0);
        model.setupAnim(state);
        if (Math.abs(body.y - 24) > 1.0e-4 || body.zRot != 0 || layer(renderer, state)) {
            throw new AssertionError("Stale animation or layer state");
        }
    }
}
