package dev.rustfabric.usage;

import java.lang.management.ManagementFactory;
import java.util.Arrays;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.item.ItemStack;

public final class Measure {
    public static void main(String[] args) {
        boolean tick = Boolean.parseBoolean(args[0]);
        int items = Integer.parseInt(args[1]);
        int blocks = Integer.parseInt(args[2]);
        int reads = Integer.parseInt(args[3]);

        var memory = ManagementFactory.getMemoryMXBean();
        long start = System.nanoTime();
        var mod = new UsageClient();
        mod.onInitializeClient();
        mod.onInitializeClient();
        long startup = System.nanoTime() - start;

        if (BuiltInRegistries.itemReads != 0 || BuiltInRegistries.blockReads != 0) {
            throw new AssertionError("Unexpected registry access during initialization");
        }
        Minecraft client = new Minecraft();
        client.player = new LocalPlayer();
        var event = ClientTickEvents.END_CLIENT_TICK;
        if (event.registered() != tick) throw new AssertionError("Wrong adapter installation");
        for (int i = 0; i < 3 && tick; i++) {
            event.handler().onEndTick(client);
            if (BuiltInRegistries.itemReads != items || BuiltInRegistries.blockReads != blocks) {
                throw new AssertionError("Unexpected registry transfers on tick " + i);
            }
        }
        if (client.reads != reads) throw new AssertionError("Incorrect JNI getter count");
        int[] fields = switch (args[4]) {
            case "display"  -> new int[] {6, 0, 3, 0, 0, 0, 3};
            case "identity" -> new int[] {3, 3, 0, 0, 0, 0, 0};
            case "details"  -> new int[] {3, 0, 0, 3, 3, 3, 0};
            case "whole"    -> new int[] {9, 6, 6, 6, 6, 6, 6};
            default         -> new int[7];
        };
        if (!Arrays.equals(fields, ItemStack.calls)) {
            throw new AssertionError("Unexpected snapshot reads " + Arrays.toString(ItemStack.calls));
        }
        long used = memory.getHeapMemoryUsage().getUsed() + memory.getNonHeapMemoryUsage().getUsed();
        var result = new StringBuilder("measure ").append(startup).append(' ').append(used)
            .append(' ').append(BuiltInRegistries.itemReads).append(' ').append(BuiltInRegistries.blockReads)
            .append(' ').append(client.reads);
        for (int calls : ItemStack.calls) result.append(' ').append(calls);
        System.out.println(result);
    }
}
