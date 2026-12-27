package dev.rustfabric.tests;

import dev.tests.RenderProbe;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.rendering.v1.ClientTooltipComponentCallback;
import net.fabricmc.fabric.api.client.rendering.v1.LivingEntityFeatureRenderEvents;
import net.fabricmc.fabric.api.client.rendering.v1.level.LevelExtractionEvents;
import net.fabricmc.fabric.api.client.rendering.v1.level.LevelRenderEvents;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.world.inventory.tooltip.TooltipComponent;

public final class RenderChecks {
    private static int observed;
    private static int calls;

    public static void onNativeExtraction() {
        calls++;
    }

    @SuppressWarnings("deprecation")
    static void before(ClientGameTestContext context) {
        context.runOnClient(client -> {
            if (LevelExtractionEvents.END_EXTRACTION != LevelRenderEvents.END_EXTRACTION
                    || LevelExtractionEvents.AFTER_BLOCK_OUTLINE_EXTRACTION
                    != LevelRenderEvents.AFTER_BLOCK_OUTLINE_EXTRACTION) {
                throw new AssertionError("Fabric no longer declares identical extraction aliases");
            }
            var cape = LivingEntityFeatureRenderEvents.ALLOW_CAPE_RENDER.invoker();
            var avatar = new AvatarRenderState();
            avatar.showCape = true;
            if (!cape.allowCapeRender(avatar)) throw new AssertionError("Cape hidden");
            avatar.isSpectator = true;
            if (cape.allowCapeRender(avatar)) throw new AssertionError("Spectator cape visible");
            avatar.isSpectator = false;
            avatar.showCape = false;
            if (cape.allowCapeRender(avatar)) throw new AssertionError("Second cape vote skipped");
            var component = ClientTooltipComponentCallback.EVENT.invoker()
                    .getClientComponent(new TooltipComponent() {});
            if (component == null || component.getWidth(client.font) != client.font.width("rf-tooltip")) {
                throw new AssertionError("First client tooltip result lost");
            }
            int start = RenderProbe.extractions();
            int baseline = calls;
            LevelExtractionEvents.END_EXTRACTION.register(frame -> {
                observed++;
                if (calls != baseline + observed || RenderProbe.extractions() != start + 2 * observed) {
                    throw new AssertionError("Duplicated or missed extraction callback");
                }
            });
        });
        context.waitFor(client -> observed > 0, 200);
    }

    static void after(ClientGameTestContext context, int preparations) {
        context.runOnClient(client -> {
            System.out.println("Observed " + observed + " alias events, each with one native call and two callbacks");
            if (RenderProbe.preparations() <= preparations) {
                throw new AssertionError("No model preparation during resource reload");
            }
        });
    }
}
