package dev.rustfabric.tests;

import net.minecraft.client.Minecraft;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.BlockItem;

final class BlockAssetChecks {
    static void afterReload(Minecraft client) {
        for (var path : new String[]{"blockstates/beacon_brick.json", "models/block/beacon_brick.json",
                "items/beacon_brick.json"}) {
            if (client.getResourceManager().getResource(Identifier.parse("rustfabric_lifecycle:" + path)).isEmpty()) {
                throw new AssertionError("Missing block resource " + path);
            }
        }
        var dead = Identifier.parse("rustfabric_lifecycle:blockstates/unreachable_block.json");
        if (client.getResourceManager().getResource(dead).isPresent()) {
            throw new AssertionError("Unused blockstate");
        }
        var id = Identifier.parse("rustfabric_lifecycle:beacon_brick");
        var models = client.getModelManager();
        if (models.getItemModel(id) == models.getItemModel(Identifier.parse("rustfabric_lifecycle:unreachable_block"))) {
            throw new AssertionError("Generated block item model was not baked");
        }
        var block = BuiltInRegistries.BLOCK.getOptional(id).orElseThrow();
        var item = BuiltInRegistries.ITEM.getOptional(id).orElseThrow();
        if (!(item instanceof BlockItem placed) || placed.getBlock() != block || block.asItem() != item) {
            throw new AssertionError("Block and item disagree after registry synchronization");
        }
        String name = item.getDefaultInstance().getItemName().getString();
        if (!name.equals("Beacon Brick") && !name.equals("Brique phare")) {
            throw new AssertionError("Missing block translation: " + name);
        }
        var building = BuiltInRegistries.CREATIVE_MODE_TAB
            .getOptional(Identifier.parse("minecraft:building_blocks")).orElseThrow();
        if (building.getDisplayItems().stream().filter(stack -> stack.is(item)).count() != 1) {
            throw new AssertionError("Missing or duplicate creative block item");
        }
    }
}
