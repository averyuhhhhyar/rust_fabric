package dev.rustfabric.samples;

import java.util.concurrent.atomic.AtomicLong;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.registries.BuiltInRegistries;

import static net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents.CLIENT_STOPPING;
import static net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.END_CLIENT_TICK;

public final class Check {
    static final AtomicLong transitions = new AtomicLong();
    private static boolean full;

    private static void expect(String name, long actual, long expected) {
        if (actual != expected) throw new AssertionError(name + " got " + actual + " expected " + expected);
    }

    private static void tick(Minecraft client) {
        END_CLIENT_TICK.handler().onEndTick(client);
    }

    private static void totals(long events, long... counters) {
        // The full build runs the original packaged bridge. Count its
        // always-eligible live handler independently of the instrumented runs.
        if (full) expect("live handler executions", Trace.total(0), events);
        else expect("dispatches", transitions.get(), events);
        for (int i = 0; i < counters.length; i++) expect("slot " + i, Trace.total(i), counters[i]);
    }

    private static void reads(LocalPlayer player, int inventory, int position, int velocity, int health) {
        expect("inventory reads", player.inventories, inventory);
        expect("position reads", player.positions, position);
        expect("velocity reads", player.velocities, velocity);
        expect("health reads", player.health, health);
    }

    private static void inventory(Minecraft client, boolean identity) {
        var player = client.player;
        tick(client);
        player.update(11);
        tick(client);
        totals(2, identity ? 2 : 18);
        reads(player, 2, 0, 0, 0);
        var stack = player.inventory.stack;
        expect("count reads", stack.counts, identity ? 0 : 2);
        expect("item reads", stack.items, identity ? 2 : 0);
        expect("name reads", stack.names, 0);
        expect("catalog initializations", BuiltInRegistries.itemReads, identity ? 1 : 0);
    }

    private static void motion(Minecraft client) {
        for (int iteration = 0; iteration < 1024; iteration++) tick(client);
        totals(0, 0);
        reads(client.player, 0, 0, 0, 0);
        client.player.sneak = true;
        tick(client);
        client.player.update(11);
        tick(client);
        totals(2, 18);
        reads(client.player, 0, 2, 0, 0);
    }

    private static void mixed(Minecraft client) {
        var previous = client.player;
        tick(client);
        totals(1, 1, 0, 0, 0, 0);
        reads(previous, 0, 0, 0, 0);
        previous.sneak = previous.sprint = previous.creative = true;
        var next = new LocalPlayer(13);
        previous.onId = () -> {
            previous.update(41);
            client.player = next;
            client.level = new ClientLevel();
        };
        tick(client);
        totals(2, 2, 7, 7, 7, 65 * 7);
        reads(previous, 1, 1, 1, 1);
        expect("shared count", previous.inventory.stack.counts, 1);
        expect("shared name", previous.inventory.stack.names, 1);
        if (client.player != next) throw new AssertionError("The mutating listener did not run");

        next.creative = true;
        tick(client);
        totals(3, 3, 7, 7, 20, 65 * 7);
        reads(next, 0, 0, 0, 1);
        next.creative = false;
        next.sprint = true;
        tick(client);
        totals(4, 4, 7, 20, 20, 65 * 7);
        reads(next, 0, 1, 1, 1);

        var nested = new LocalPlayer(19);
        next.sneak = next.creative = nested.sneak = true;
        next.onVelocity = () -> {
            client.player = nested;
            tick(client);
            totals(5, 5, 26, 20, 20, 65 * 26);
            client.player = next;
        };
        tick(client);
        totals(6, 6, 39, 33, 33, 65 * 39);
        reads(nested, 1, 1, 1, 1);
        reads(next, 1, 2, 2, 2);

        next.onVelocity = () -> { throw new IllegalStateException("probe"); };
        try {
            tick(client);
            throw new AssertionError("Snapshot exception was lost");
        } catch (IllegalStateException expected) {
            if (!"probe".equals(expected.getMessage())) throw expected;
        }
        totals(6, 6, 39, 33, 33, 65 * 39);
        next.sneak = next.sprint = false;
        tick(client);
        totals(7, 7, 39, 33, 46, 65 * 39);
        reads(next, 2, 3, 3, 3);
        next.creative = false;
        next.ground = true;
        tick(client);
        totals(8, 8, 39, 33, 46, 65 * 39, 13);
        reads(next, 2, 4, 3, 3);
        expect("item catalog", BuiltInRegistries.itemReads, full ? 1 : 0);
    }

    private static void await(int slot, int expected) throws InterruptedException {
        long start = System.nanoTime();
        while (Trace.total(slot) != expected) {
            if (System.nanoTime() - start > 5_000_000_000L) {
                throw new AssertionError("Future deadline in slot " + slot);
            }
            Thread.sleep(1L);
        }
    }

    private static void pending(Minecraft client) throws InterruptedException {
        tick(client);
        await(0, 7);
        client.player.update(11);
        for (int iteration = 0; iteration < 64; iteration++) tick(client);
        expect("pending future deliveries", Trace.total(0), 7);
        CLIENT_STOPPING.handler().onClientStopping(client);
        await(1, 1);
    }

    public static void main(String[] args) throws InterruptedException {
        full = args[0].equals("full");
        new SamplesClient().onInitializeClient();
        var client = new Minecraft();
        for (int iteration = 0; iteration < 128; iteration++) tick(client);
        totals(0, 0);
        client.player = new LocalPlayer(7);
        switch (args[0]) {
            case "count" -> inventory(client, false);
            case "identity" -> inventory(client, true);
            case "motion" -> motion(client);
            case "mixed", "full" -> mixed(client);
            case "pending" -> pending(client);
            default -> throw new AssertionError("Unknown snapshot case");
        }
        if (full) System.out.println("full passed with " + Trace.total(0) + " live callbacks on the packaged bridge");
        else System.out.println(args[0] + " passed with " + transitions + " native entries");
    }
}
