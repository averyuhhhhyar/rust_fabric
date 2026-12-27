package dev.rustfabric.tests;

import java.util.ArrayList;
import net.fabricmc.fabric.api.transfer.v1.context.ContainerItemContext;
import net.fabricmc.fabric.api.transfer.v1.fluid.FluidStorage;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;

public final class FluidProviderChecks {
    private FluidProviderChecks() {}

    private static final ThreadLocal<Integer> FLUID_CALLS = new ThreadLocal<>();

    public static void onFluidProvider() {
        Integer count = FLUID_CALLS.get();
        if (count != null) FLUID_CALLS.set(count + 1);
    }

    static void verify(GameTestHelper test, ServerPlayer player, ContainerItemContext context,
            Item plain, Item gem, Item tool) {
        var hand = InteractionHand.MAIN_HAND;
        try {
            FLUID_CALLS.set(0);
            dev.tests.FluidProbe.providers(true);
            player.setItemInHand(hand, new ItemStack(plain, 2));
            var combined = context.find(FluidStorage.ITEM);
            test.assertTrue(FLUID_CALLS.get() == 2 && dev.tests.FluidProbe.providers(true) == 1234,
                "One per-item dispatch followed by one general dispatch");
            var amounts = new ArrayList<Long>();
            for (var view : combined) amounts.add(view.getCapacity());
            test.assertTrue(amounts.equals(java.util.List.of(27000L, 81000L, 81000L, 27000L, 81000L)),
                "Per-item matching providers before general ones");
            player.setItemInHand(hand, gem.getDefaultInstance());
            test.assertTrue(context.find(FluidStorage.ITEM) != null && FLUID_CALLS.get() == 4
                && dev.tests.FluidProbe.providers(true) == 54, "Empty per-item result still uses fallback once");
            player.setItemInHand(hand, tool.getDefaultInstance());
            test.assertTrue(context.find(FluidStorage.ITEM) == null && FLUID_CALLS.get() == 5
                && dev.tests.FluidProbe.providers(false) == 4, "Unrelated item only queries the general provider");
        } finally {
            FLUID_CALLS.remove();
            dev.tests.FluidProbe.providers(false);
            player.setItemInHand(hand, plain.getDefaultInstance());
        }
    }
}
