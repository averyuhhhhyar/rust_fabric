package dev.rustfabric.usage;

import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.management.ManagementFactory;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.item.ItemStack;

public final class Measure {
    private static void earlySnapshot() throws Throwable {
        var lookup = MethodHandles.privateLookupIn(NativeBridge.class, MethodHandles.lookup());
        var encode = lookup.findStatic(NativeBridge.class, "stackData",
            MethodType.methodType(byte[].class, Object.class));
        var catalog = lookup.findStatic(NativeBridge.class, "itemKeys", MethodType.methodType(byte[].class));
        Object stack = new ItemStack(false);
        byte[] expected = {0, 0, 0, 1, 1, 0, 0, 0, 0}; // one present slot with catalog ID zero
        for (int i = 0; i < 3; ++i) {
            if (!Arrays.equals(expected, (byte[]) encode.invokeExact(stack)))
                throw new AssertionError("Snapshot ID changed after a catalog read");
            var key = new String((byte[]) catalog.invokeExact(), StandardCharsets.UTF_8);
            if (!key.equals("demo:custom\n") || BuiltInRegistries.itemReads != 1)
                throw new AssertionError("Item catalog initialized more than once");
        }
    }

    public static void main(String[] args) throws Throwable {
        if (args.length == 1 && args[0].equals("early")) {
            earlySnapshot();
            return;
        }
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
