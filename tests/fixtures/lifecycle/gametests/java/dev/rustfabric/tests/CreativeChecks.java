package dev.rustfabric.tests;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import net.fabricmc.fabric.api.creativetab.v1.CreativeModeTabEvents;
import net.fabricmc.fabric.api.creativetab.v1.FabricCreativeModeTabOutput;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.item.CreativeModeTab;
import net.minecraft.world.item.ItemStack;

final class CreativeChecks {
    private static final String MOD = "rustfabric_lifecycle:";
    private static final Identifier SAMPLES = Identifier.parse(MOD + "samples");
    private static final String GEM = MOD + "gem";
    private static final String TOOL = MOD + "tool";
    private static final String BRICK = MOD + "beacon_brick";
    private static final String EGG = MOD + "glider_spawn_egg";
    private static final String BUCKET = MOD + "nectar_bucket";
    private static final List<String> PARENT = List.of(BRICK, MOD + "plain", GEM, BUCKET,
        "minecraft:diamond", TOOL, "minecraft:emerald");
    private static final List<String> SEARCH = List.of(GEM, BUCKET, "minecraft:diamond", EGG, TOOL);

    private static List<String> ids(Collection<ItemStack> entries) {
        return entries.stream().map(stack -> {
            if (stack.getCount() != 1) throw new AssertionError("Non-unit tab stack " + stack);
            return BuiltInRegistries.ITEM.getKey(stack.getItem()).toString();
        }).toList();
    }

    private static void check(Collection<ItemStack> display, Collection<ItemStack> search) {
        if (!ids(display).equals(PARENT) || !ids(search).equals(SEARCH)) {
            throw new AssertionError("Unexpected creative entries " + ids(display) + " / " + ids(search));
        }
    }

    static void verify(ServerLevel level) {
        BuiltInRegistries.CREATIVE_MODE_TAB.getOptional(SAMPLES).orElseThrow();
        var params = new CreativeModeTab.ItemDisplayParameters(level.enabledFeatures(), false, level.registryAccess());
        for (int attempt = 0; attempt < 2; attempt++) {
            var display = new ArrayList<ItemStack>();
            var search = new ArrayList<ItemStack>();
            var output = new FabricCreativeModeTabOutput(params, display, search);
            var tab = ResourceKey.create(Registries.CREATIVE_MODE_TAB, SAMPLES);
            CreativeModeTabEvents.modifyOutputEvent(tab).invoker().modifyOutput(output);
            check(display, search);
            display.forEach(stack -> stack.setCount(0));
        }
        var display = new ArrayList<ItemStack>();
        var search = new ArrayList<ItemStack>();
        var output = new FabricCreativeModeTabOutput(params, display, search);
        var ingredients = ResourceKey.create(Registries.CREATIVE_MODE_TAB, Identifier.parse("minecraft:ingredients"));
        CreativeModeTabEvents.modifyOutputEvent(ingredients).invoker().modifyOutput(output);
        var parentIds = ids(display).stream().filter(id -> id.startsWith(MOD)).toList();
        var searchIds = ids(search).stream().filter(id -> id.startsWith(MOD)).toList();
        if (!parentIds.equals(List.of(BRICK, GEM)) || !searchIds.equals(List.of(GEM, EGG))) {
            throw new AssertionError("Mixed per-item and tab edits " + parentIds + " / " + searchIds);
        }
    }

    /** Inspect Minecraft's rebuilt lists rather than firing the invoker. */
    static void live() {
        var tab = BuiltInRegistries.CREATIVE_MODE_TAB.getOptional(SAMPLES).orElseThrow();
        var gem = BuiltInRegistries.ITEM.getOptional(Identifier.parse(GEM)).orElseThrow();
        if (!tab.getIconItem().is(gem) || !tab.getDisplayName().getString().equals("Lifecycle Samples")) {
            throw new AssertionError("Wrong tab icon or translated title");
        }
        check(tab.getDisplayItems(), tab.getSearchTabDisplayItems());
    }
}
