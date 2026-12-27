package dev.rustfabric.tests;

import com.mojang.blaze3d.platform.InputConstants;
import dev.tests.KeyProbe;
import java.util.Arrays;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingContext;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.minecraft.client.KeyMapping;

final class ClientKeyChecks {
    private static KeyMapping key(String path) {
        return KeyMapping.get("key.rustfabric_lifecycle." + path);
    }

    static void run(ClientGameTestContext context) {
        SoundChecks.run(context);
    }

    static void exercise(ClientGameTestContext context) {
        context.runOnClient(client -> {
            RegistrySyncChecks.additions();
            var action = key("pulse");
            if (action == null || !action.isDefault()
                    || Arrays.stream(client.options.keyMappings).filter(key -> key == action).count() != 1
                    || KeyMappingContext.of(action) != KeyMappingContext.IN_GAME
                    || KeyMappingContext.of(key("menu")) != KeyMappingContext.IN_SCREEN
                    || KeyMappingContext.of(key("other")) != KeyMappingContext.ALL
                    || !key("unbound").isUnbound()
                    || !action.getCategory().label().getString().equals("Lifecycle")) {
                throw new AssertionError("Key registration or context");
            }
            var bound = KeyMappingHelper.getBoundKeyOf(action);
            var menu = key("menu");
            if (bound.getValue() != InputConstants.KEY_F19
                    || !bound.equals(KeyMappingHelper.getBoundKeyOf(menu))
                    || !bound.equals(KeyMappingHelper.getBoundKeyOf(key("other")))) {
                throw new AssertionError("Default physical mapping: " + bound.getName());
            }
            // Fabric includes the active contexts in KeyMapping.same.
            if (action.same(menu) || !action.same(key("other"))) {
                throw new AssertionError("Disjoint and overlapping key contexts");
            }
        });
        try {
            context.runOnClient(client -> {
                var action = key("pulse");
                action.setDown(true);
                var bound = KeyMappingHelper.getBoundKeyOf(action);
                KeyMapping.click(bound);
                KeyMapping.click(bound);
            });
            // 2 queued clicks, original binding, conflicting action, held and active.
            context.waitFor(client -> KeyProbe.state() == 0xf02, 100);
            context.runOnClient(client -> {
                var other = InputConstants.Type.KEYBOARD.getOrCreate(InputConstants.KEY_F20);
                key("pulse").setDown(false);
                key("pulse").setKey(other);
                KeyMapping.resetMapping();
                KeyMapping.click(other);
            });
            // 3 clicks total, active, released, rebound and no conflict.
            context.waitFor(client -> KeyProbe.state() == 0x803, 100);
        } finally {
            context.runOnClient(client -> {
                var action = key("pulse");
                action.setDown(false);
                action.setKey(action.getDefaultKey());
                KeyMapping.resetMapping();
            });
        }
        context.waitFor(client -> KeyProbe.state() == 0xb03, 100);
    }
}
