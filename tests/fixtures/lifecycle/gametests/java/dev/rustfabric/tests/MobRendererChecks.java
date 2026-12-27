package dev.rustfabric.tests;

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

    private static <S extends LivingEntityRenderState> void check(
            MobRenderer<ContentMobs.Actor, S, ?> renderer, ContentMobs.Actor actor) {
        var state = renderer.createRenderState(actor, 0);
        var slime = Identifier.parse("minecraft:textures/entity/slime/slime.png");
        var magma = Identifier.parse("minecraft:textures/entity/slime/magmacube.png");
        if (!renderer.getTextureLocation(state).equals(slime)) throw new AssertionError("Default texture");
        actor.setRustData(1);
        renderer.extractRenderState(actor, state, 0);
        if (!renderer.getTextureLocation(state).equals(magma)) throw new AssertionError("Variant texture");
        actor.setRustData(2);
        renderer.extractRenderState(actor, state, 0);
        if (!renderer.getTextureLocation(state).equals(slime)) throw new AssertionError("Reused render state");
    }
}
