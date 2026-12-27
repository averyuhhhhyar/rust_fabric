package dev.rustfabric.samples;

import java.util.concurrent.atomic.AtomicLong;
import net.minecraft.client.Minecraft;
import net.minecraft.world.phys.Vec3;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.registries.BuiltInRegistries;

import static net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents.CLIENT_STOPPING;
import static net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.END_CLIENT_TICK;
import static net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.START_CLIENT_TICK;
import static net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents.DISCONNECT;
import static net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents.JOIN;
import static net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.SERVER_STARTED;
import static net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.SERVER_STOPPED;

public final class Check {
    static final AtomicLong transitions = new AtomicLong();
    private static boolean full;
    private static final int START_BUSY = 512;
    private static final int END_BUSY = START_BUSY + 32;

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

    private static long bits(float value) {
        return Integer.toUnsignedLong(Float.floatToRawIntBits(value));
    }

    private static long raw(double value) {
        return Double.doubleToRawLongBits(value);
    }

    private static void vectors(Minecraft client) {
        var player = client.player;
        player.point = new Vec3(1, 2, 0);
        player.motion = new Vec3(4, 5, 0);
        tick(client);
        tick(client);
        reads(player, 0, 2, 0, 0);
        totals(0, 0);

        // The getter mutates the player. Capture its original value once.
        player.point = new Vec3(1, 2, -0.0);
        player.onPosition = () -> player.point = new Vec3(1, 3, -0.0);
        tick(client);
        totals(1, 1, raw(1), raw(2), raw(-0.0), raw(0), 0);
        tick(client);
        totals(2, 2, raw(1), raw(3), raw(-0.0), raw(0), 0);
        reads(player, 0, 4, 2, 0);

        player.motion = new Vec3(4, 5, -0.0);
        tick(client);
        tick(client);
        totals(3, 2, raw(1), raw(3), raw(-0.0), raw(0), 65, raw(4), raw(5), raw(-0.0));
        player.motion = new Vec3(4, Double.MIN_VALUE, -0.0);
        tick(client);
        totals(4, 2, raw(1), raw(3), raw(-0.0), raw(0), 130, raw(4), 1, raw(-0.0));

        double a = Double.longBitsToDouble(0x7ff8000000000001L);
        double b = Double.longBitsToDouble(0x7ff8000000000002L);
        player.point = new Vec3(1.25, 3, -0.0);
        player.motion = new Vec3(a, Double.MIN_VALUE, -0.0);
        tick(client);
        tick(client);
        totals(5, 3, raw(1.25), raw(3), raw(-0.0), raw(-0.0), 195, raw(a), 1, raw(-0.0));
        player.motion = new Vec3(b, Double.MIN_VALUE, -0.0);
        tick(client);
        totals(6, 3, raw(1.25), raw(3), raw(-0.0), raw(-0.0), 260, raw(b), 1, raw(-0.0));

        player.point = new Vec3(10, 3, -0.0);
        player.onPosition = () -> {
            player.point = new Vec3(11, 3, -0.0);
            tick(client);
            totals(7, 4, raw(11));
        };
        tick(client);
        totals(8, 5, raw(10));
        tick(client);
        totals(9, 6, raw(11));
        reads(player, 0, 13, 11, 0);

        player.motion = new Vec3(1, 2, 3);
        client.level = new ClientLevel();
        tick(client);
        totals(9, 6);
        player.motion = new Vec3(1, 2, 4);
        tick(client);
        totals(10, 6, raw(11), raw(3), raw(-0.0), raw(-0.0), 325, raw(1), raw(2), raw(4));
        client.player = new LocalPlayer(42);
        tick(client);
        client.player = null;
        tick(client);
        client.player = player;
        tick(client);
        totals(10, 6);
        reads(player, 0, 16, 14, 0);
    }

    private static void vitals(Minecraft client) {
        var player = client.player;
        player.healthPoints = 0f;
        tick(client);
        tick(client);
        totals(0, 0, 0, 0, 0);

        // One listener both tests and consumes the original sample.
        player.healthPoints = -0f;
        player.onHealth = () -> player.healthPoints = 2f;
        tick(client);
        totals(1, 1, bits(-0f), 0, 0);
        reads(player, 0, 0, 0, 3);
        tick(client);
        totals(2, 2, bits(2f), 0, 0);

        float first = Float.intBitsToFloat(0x7fc00001);
        float second = Float.intBitsToFloat(0x7fc00002);
        player.healthPoints = first;
        tick(client);
        tick(client);
        totals(3, 3, bits(first), 1, bits(first));
        player.healthPoints = second;
        tick(client);
        totals(4, 4, bits(second), 2, bits(second));

        // Nested selection finishes first. The suspended frame still
        // delivers its own health and shares it with its later listener.
        player.healthPoints = 4.5f;
        player.onHealth = () -> {
            player.healthPoints = 6f;
            tick(client);
            totals(5, 5, bits(6f), 2, bits(second));
        };
        tick(client);
        totals(6, 6, bits(4.5f), 3, bits(4.5f));
        tick(client);
        totals(7, 7, bits(6f), 3, bits(4.5f));
        reads(player, 0, 0, 0, 10);

        client.level = new ClientLevel();
        player.healthPoints = 12f;
        tick(client);
        client.player = new LocalPlayer(25);
        tick(client);
        client.player = null;
        tick(client);
        client.player = player;
        player.healthPoints = 15f;
        tick(client);
        totals(7, 7, bits(6f), 3, bits(4.5f));
        reads(player, 0, 0, 0, 12);
        player.healthPoints = 20f;
        tick(client);
        totals(8, 8, bits(20f), 4, bits(20f));
        reads(player, 0, 0, 0, 13);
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
        expect("busy entries", transitions.get(), 1);
        reads(client.player, 1, 0, 0, 0);
        expect("busy count reads", client.player.inventory.stack.counts, 1);
        CLIENT_STOPPING.handler().onClientStopping(client);
        await(1, 1);
    }

    private static void awaitCount(int word, int expected) throws ReflectiveOperationException, InterruptedException {
        var type = Class.forName(NativeBridge.class.getName() + "$Registrations");
        var count = type.getDeclaredMethod("count", int.class);
        count.setAccessible(true);
        long start = System.nanoTime();
        while ((int) count.invoke(null, word) != expected) {
            if (System.nanoTime() - start > 5_000_000_000L) {
                throw new AssertionError("Publication timeout at word " + word + " expected " + expected);
            }
            Thread.sleep(1L);
        }
    }

    private static void admission(Minecraft client) throws ReflectiveOperationException, InterruptedException {
        var player = client.player;
        player.sneak = true;
        player.onInventory = () -> tick(client);
        tick(client);
        await(1, 7);
        await(2, 7);
        // Nested reads can reserve work before the outer Rust handler starts.
        // Both entries were justified when Java made its selection.
        totals(2, 1, 7, 7, 0, 0, 0, 0);
        awaitCount(38, 65);
        awaitCount(END_BUSY, Integer.MIN_VALUE);
        awaitCount(END_BUSY + 1, Integer.MIN_VALUE);
        for (int i = 0; i < 128; ++i) tick(client);
        reads(player, 2, 0, 0, 0);
        totals(2, 1, 7, 7, 0, 0, 0, 0);

        player.sprint = true;
        player.update(11);
        tick(client);
        awaitCount(END_BUSY + 1, Integer.MIN_VALUE);
        tick(client);
        await(3, 22);
        awaitCount(END_BUSY + 1, Integer.MIN_VALUE | 1);
        for (int i = 0; i < 128; ++i) tick(client);
        totals(4, 1, 7, 7, 22, 0, 0, 0);
        reads(player, 4, 0, 0, 0);

        // Another event owns a separate bit at exactly the same slot.
        for (int i = 0; i < 64; ++i) START_CLIENT_TICK.handler().onStartTick(client);
        await(5, 11);
        awaitCount(START_BUSY, Integer.MIN_VALUE);
        awaitCount(START_BUSY + 1, 0);
        totals(5, 1, 7, 7, 22, 0, 11, 0);

        // Slot 64 was installed after the first selection. It has its own
        // busy bit even when the first two words already have active workers.
        player.creative = true;
        tick(client);
        await(4, 11);
        awaitCount(END_BUSY + 2, 1);
        for (int i = 0; i < 128; ++i) tick(client);
        totals(6, 1, 7, 7, 22, 11, 11, 0);
        reads(player, 6, 0, 0, 0);
        disconnect(client);
        client.connection = new ClientPacketListener();
        await(6, 6);
        for (int word = START_BUSY; word < END_BUSY + 32; ++word) awaitCount(word, 0);
        player.creative = player.sprint = false;
        tick(client);
        await(1, 18);
        await(2, 18);
        totals(8, 1, 18, 18, 22, 11, 11, 6);
        CLIENT_STOPPING.handler().onClientStopping(client);
        await(6, 8);
        for (int word = START_BUSY; word < END_BUSY + 32; ++word) awaitCount(word, 0);
    }

    private static void wide(Minecraft client) throws ReflectiveOperationException, InterruptedException {
        var player = client.player;
        var start = START_CLIENT_TICK.handler();
        tick(client);
        await(2, 7);
        awaitCount(END_BUSY, 1);
        player.sneak = true;
        start.onStartTick(client);
        await(1, 7);
        awaitCount(START_BUSY + 31, 0); // One running, still room to queue.
        start.onStartTick(client);
        awaitCount(START_BUSY + 31, Integer.MIN_VALUE);
        for (int i = 0; i < 128; ++i) start.onStartTick(client);
        totals(3, 0, 7, 7, 0);
        reads(player, 3, 0, 0, 0);

        // The 1,025th registration falls back to Rust. END's first busy
        // bit must neither hide its first input nor grant extra capacity.
        player.sprint = true;
        for (int i = 0; i < 3; ++i) start.onStartTick(client);
        await(3, 7);
        totals(6, 0, 7, 7, 7);
        reads(player, 6, 0, 0, 0);

        // No JOIN or DISCONNECT. All 1,025 slots reject the first new
        // tick. Its empty mask must still retire the full ordered queue
        // and both other workers, without sampling another inventory.
        client.connection = new ClientPacketListener();
        player.sprint = false;
        start.onStartTick(client);
        await(6, 3);
        awaitCount(START_BUSY + 31, 0);
        awaitCount(END_BUSY, 0);
        totals(7, 0, 7, 7, 7, 0, 0, 3);
        reads(player, 6, 0, 0, 0);
        player.update(11);
        start.onStartTick(client);
        await(1, 18);
        totals(8, 0, 18, 7, 7, 0, 0, 3);

        // Explicit disconnect must also drop a queued input. No later
        // client tick may be required to clear the busy word.
        start.onStartTick(client);
        awaitCount(START_BUSY + 31, Integer.MIN_VALUE);
        disconnect(client);
        await(6, 4);
        awaitCount(START_BUSY + 31, 0);
        totals(10, 0, 18, 7, 7, 0, 0, 4);
        client.connection = new ClientPacketListener();
        start.onStartTick(client);
        await(1, 29);
        CLIENT_STOPPING.handler().onClientStopping(client);
        await(6, 5);
        totals(12, 0, 29, 7, 7, 0, 0, 5);
        reads(player, 9, 0, 0, 0);
    }

    private static void disconnect(Minecraft client) {
        DISCONNECT.handler().onPlayDisconnect(client.connection, client);
    }

    private static void retireFromNetwork(Minecraft client, ClientPacketListener connection) {
        var task = new java.util.concurrent.FutureTask<Void>(() -> {
            DISCONNECT.handler().onPlayDisconnect(connection, client);
            return null;
        });
        Thread.ofPlatform().name("simulated-network-disconnect").start(task);
        try {
            task.get(5, java.util.concurrent.TimeUnit.SECONDS);
        } catch (Exception error) {
            throw new AssertionError("Network disconnect failed", error);
        }
    }

    private static void history(long events, int changes, int once, int local)
            throws ReflectiveOperationException, InterruptedException {
        awaitCount(END_BUSY, 0);
        totals(events, changes, once, local);
    }

    private static void peerHistory(Minecraft client) throws ReflectiveOperationException, InterruptedException {
        var player = client.player;
        var slots = player.inventory;
        tick(client);
        history(1, 0, 1, 1);
        slots.selected = 1;
        tick(client);
        history(2, 1, 1, 1);

        // Keep player and level. Only connection-scoped listeners reset.
        var previous = client.connection;
        client.connection = new ClientPacketListener();
        JOIN.handler().onPlayReady(client.connection, new Object(), client);
        slots.selected = 2;
        tick(client);
        history(4, 1, 2, 1);
        JOIN.handler().onPlayReady(client.connection, new Object(), client);
        retireFromNetwork(client, previous);
        tick(client);
        history(6, 1, 2, 1);
        slots.selected = 3;
        tick(client);
        history(7, 2, 2, 1);

        // The interrupted getter returns 4 after the new session sampled 5.
        // It cannot change that baseline or trigger an obsolete capture.
        slots.selected = 4;
        slots.onSlot = () -> {
            client.connection = new ClientPacketListener();
            JOIN.handler().onPlayReady(client.connection, new Object(), client);
            slots.selected = 5;
            tick(client);
        };
        tick(client);
        history(9, 2, 3, 1);
        tick(client);
        history(9, 2, 3, 1);
        slots.selected = 6;
        tick(client);
        history(10, 3, 3, 1);

        client.level = new ClientLevel();
        tick(client);
        history(11, 3, 4, 2);
        retireFromNetwork(client, client.connection);
        slots.selected = 7;
        tick(client);
        history(12, 3, 4, 2);
        client.connection = new ClientPacketListener();
        tick(client);
        history(13, 3, 5, 2);
        reads(player, 11, 0, 0, 8);

        // A JOIN in getConnection must not consume the successor's first
        // sample, even when it returns the new handler and player is unchanged.
        client.onConnection = () -> {
            client.connection = new ClientPacketListener();
            JOIN.handler().onPlayReady(client.connection, new Object(), client);
            return client.connection;
        };
        tick(client);
        history(14, 3, 5, 2);
        reads(player, 11, 0, 0, 8);
        tick(client);
        history(15, 3, 6, 2);

        // The first lookup can return a previously unseen stale handler.
        // Keep the unscoped local callback and the real JOIN's generation.
        var fresh = new Minecraft();
        fresh.player = new LocalPlayer(13);
        fresh.onConnection = () -> {
            var stale = fresh.connection;
            fresh.connection = new ClientPacketListener();
            JOIN.handler().onPlayReady(fresh.connection, new Object(), fresh);
            return stale;
        };
        tick(fresh);
        history(17, 3, 6, 3);
        reads(fresh.player, 0, 0, 0, 0);
        tick(fresh);
        history(18, 3, 7, 3);
        reads(fresh.player, 1, 0, 0, 1);

        // A first lookup nested on the same peer without any JOIN still
        // belongs to the same session. Both frames observe the slot.
        var nested = new Minecraft();
        nested.player = new LocalPlayer(17);
        nested.onConnection = () -> {
            tick(nested);
            nested.player.inventory.selected = 1;
            return nested.connection;
        };
        tick(nested);
        history(20, 4, 8, 4);
        reads(nested.player, 2, 0, 0, 2);
    }

    private static void replacement(Minecraft client) throws InterruptedException, ReflectiveOperationException {
        var previous = client.connection;
        var player = client.player;
        tick(client);
        await(1, 7);
        awaitCount(END_BUSY, 1);

        // The old listener is saturated and no tick with a new player is
        // eligible. JOIN itself must unblock it before an old close arrives.
        client.connection = new ClientPacketListener();
        client.player = null;
        JOIN.handler().onPlayReady(client.connection, new Object(), client);
        await(6, 1);
        awaitCount(END_BUSY, 0);
        totals(2, 0, 7, 0, 0, 0, 0, 1);
        client.player = player;
        tick(client);
        await(1, 14);
        awaitCount(END_BUSY, 1);

        // A duplicate JOIN, stale notification and delayed disconnect must
        // leave the replacement worker running and its busy word intact.
        JOIN.handler().onPlayReady(client.connection, new Object(), client);
        JOIN.handler().onPlayReady(previous, new Object(), client);
        retireFromNetwork(client, previous);
        for (int i = 0; i < 64; ++i) tick(client);
        totals(6, 0, 14, 0, 0, 0, 0, 1, 1);
        reads(player, 2, 0, 0, 0);
        retireFromNetwork(client, client.connection);
        await(6, 2);
        awaitCount(END_BUSY, 0);
        totals(7, 0, 14, 0, 0, 0, 0, 2, 2);
    }

    private static void network(Minecraft client) throws InterruptedException, ReflectiveOperationException {
        var player = client.player;
        client.player = null;
        retireFromNetwork(client, client.connection);
        client.player = player;
        tick(client);
        totals(1, 0, 0);
        reads(player, 0, 0, 0, 0);

        client.connection = new ClientPacketListener();
        player.onInventory = () -> retireFromNetwork(client, client.connection);
        tick(client);
        tick(client);
        totals(3, 0, 0);
        reads(player, 1, 0, 0, 0);

        var previous = new ClientPacketListener();
        client.connection = previous;
        tick(client);
        await(1, 7);
        client.connection = new ClientPacketListener();
        tick(client);
        // The only slot was busy. No JOIN or old DISCONNECT may be
        // needed to release it, and the rejected tick must not sample.
        await(6, 1);
        awaitCount(END_BUSY, 0);
        totals(5, 0, 7, 0, 0, 0, 0, 1);
        reads(player, 2, 0, 0, 0);
        retireFromNetwork(client, previous);
        tick(client);
        await(1, 14);
        retireFromNetwork(client, previous);
        awaitCount(END_BUSY, 1);
        totals(8, 0, 14, 0, 0, 0, 0, 1);

        // This close has no following tick and no live client player.
        client.player = null;
        retireFromNetwork(client, client.connection);
        await(6, 2);
        awaitCount(END_BUSY, 0);
        totals(9, 0, 14, 0, 0, 0, 0, 2);

        // A nested lookup sees the replacement first. Both frames must
        // reject the old handler, even after capacity has returned.
        client.player = player;
        var occupied = new ClientPacketListener();
        client.connection = occupied;
        tick(client);
        await(1, 21);
        client.connection = new ClientPacketListener();
        client.onConnection = () -> {
            tick(client);
            return occupied;
        };
        tick(client);
        await(6, 3);
        awaitCount(END_BUSY, 0);
        totals(11, 0, 21, 0, 0, 0, 0, 3);
        retireFromNetwork(client, client.connection);
        tick(client);
        retireFromNetwork(client, occupied);
        client.connection = occupied;
        tick(client);
        totals(13, 0, 21, 0, 0, 0, 0, 3, 7);
        reuseOwner();
        // Exercise exhaustion without billions of connections. This checked
        // JVM ends after this mode, so the counter cannot affect another test.
        var session = Class.forName("dev.rustfabric.samples.NativeBridge$Session");
        var generation = session.getDeclaredField("generation");
        generation.setAccessible(true);
        generation.setInt(null, Integer.MAX_VALUE);
        client.connection = new ClientPacketListener();
        try {
            tick(client);
            throw new AssertionError("Wrapped a play session token");
        } catch (ArithmeticException expected) {
            expect("generation after overflow", generation.getInt(null), Integer.MAX_VALUE);
        }
        totals(18, 0, 51, 0, 0, 0, 0, 5, 9);
    }

    // Model a weak client disappearing without a close, without relying
    // on the VM's choice of when to collect an unreachable owner.
    private static void reuseOwner() throws ReflectiveOperationException, InterruptedException {
        var abandoned = new Minecraft();
        abandoned.player = new LocalPlayer(13);
        tick(abandoned);
        await(1, 34);
        awaitCount(END_BUSY, 1);

        var independent = new Minecraft();
        independent.player = new LocalPlayer(19);
        tick(independent);
        independent.level = new ClientLevel();
        tick(independent);
        totals(14, 0, 34, 0, 0, 0, 0, 3, 7);
        reads(independent.player, 0, 0, 0, 0);

        var session = Class.forName("dev.rustfabric.samples.NativeBridge$Session");
        var scope = session.getDeclaredMethod("scope", Object.class);
        scope.setAccessible(true);
        // Reusing a second, idle slot must not retire the active owner's
        // permit. Leave both weak references clear for the next owner.
        var idle = new Minecraft();
        idle.player = new LocalPlayer(23);
        tick(idle);
        ((java.lang.ref.Reference<?>) scope.invoke(null, idle)).clear();
        var other = new Minecraft();
        other.player = new LocalPlayer(29);
        tick(other);
        totals(14, 0, 34, 0, 0, 0, 0, 3, 7);
        reads(other.player, 0, 0, 0, 0);
        ((java.lang.ref.Reference<?>) scope.invoke(null, abandoned)).clear();
        ((java.lang.ref.Reference<?>) scope.invoke(null, other)).clear();
        // A second weak owner may also disappear before its first tick.
        ((java.lang.ref.Reference<?>) scope.invoke(null, new Minecraft())).clear();

        var replacement = new Minecraft();
        replacement.player = new LocalPlayer(17);
        // The nested tick claims the reused owner first. The only slot
        // is still busy so this is a retirement without a payload.
        replacement.onConnection = () -> {
            tick(replacement);
            return null;
        };
        tick(replacement);
        expect("one retirement on slot reuse", transitions.get(), 15);
        await(6, 4);
        awaitCount(END_BUSY, 0);
        reads(replacement.player, 0, 0, 0, 0);
        tick(replacement);
        await(1, 51);
        awaitCount(END_BUSY, 1);
        retireFromNetwork(replacement, abandoned.connection);
        for (int i = 0; i < 32; ++i) tick(replacement);
        totals(17, 0, 51, 0, 0, 0, 0, 4, 8);
        reads(replacement.player, 1, 0, 0, 0);
        retireFromNetwork(replacement, replacement.connection);
        await(6, 5);
        awaitCount(END_BUSY, 0);
        java.lang.ref.Reference.reachabilityFence(independent);
    }

    private static void scopes(Minecraft client) throws InterruptedException {
        var first = client.player;
        first.onInventory = () -> disconnect(client);
        tick(client);
        // The Java getter retired its own session. Synchronous observers
        // still receive their captured values. No future should be started.
        totals(2, 7, 0, 0, 7);
        client.connection = new ClientPacketListener();
        first.onId = () -> {
            retireFromNetwork(client, client.connection);
            client.connection = new ClientPacketListener();
            client.player = new LocalPlayer(13);
            client.player.creative = true;
            tick(client);
        };
        tick(client);
        // The previous synchronous Rust callback disconnected. A nested
        // tick belongs to a new session and sees the late registration.
        await(1, 13);
        await(2, 13);
        totals(5, 27, 13, 13, 27);

        var other = new Minecraft();
        other.player = new LocalPlayer(11);
        other.player.creative = true;
        tick(other);
        await(1, 24);
        await(2, 24);
        totals(6, 38, 24, 24, 38);
        client.player.onId = () -> { throw new IllegalStateException("observer"); };
        try {
            disconnect(client);
            throw new AssertionError("Observer exception swallowed");
        } catch (IllegalStateException expected) {
            if (!"observer".equals(expected.getMessage())) throw expected;
        }
        await(6, 2);
        client.connection = new ClientPacketListener();
        client.player = new LocalPlayer(17);
        client.player.creative = true;
        tick(client);
        await(1, 41);
        await(2, 41);
        totals(8, 55, 41, 41, 55, 0, 0, 2);
        CLIENT_STOPPING.handler().onClientStopping(other);
        await(6, 4);
        CLIENT_STOPPING.handler().onClientStopping(client);
        await(6, 6);
        totals(10, 55, 41, 41, 55, 0, 0, 6);
    }

    private static void backlog(Minecraft client) throws InterruptedException {
        var player = client.player;
        tick(client);
        await(1, 7);
        await(2, 7);
        for (int i = 1; i < 64; ++i) {
            player.update(i + 7);
            tick(client);
        }
        reads(player, 2, 64, 0, 0);
        totals(64, 0, 7, 7);
        player.onId = () -> { throw new IllegalStateException("failed stop observer"); };
        try {
            CLIENT_STOPPING.handler().onClientStopping(client);
            throw new AssertionError("stop observer did not throw");
        } catch (IllegalStateException expected) {
            if (!"failed stop observer".equals(expected.getMessage())) throw expected;
        }
        await(6, 2);
    }

    public static void main(String[] args) throws InterruptedException, ReflectiveOperationException {
        full = args[0].equals("full");
        new SamplesClient().onInitializeClient();
        if (SERVER_STARTED.registered() != full || SERVER_STOPPED.registered() != full) {
            throw new AssertionError("Unexpected server decoration lifecycle registration");
        }
        var client = new Minecraft();
        for (int iteration = 0; iteration < 128; iteration++) tick(client);
        totals(0, 0);
        client.player = new LocalPlayer(7);
        switch (args[0]) {
            case "count" -> inventory(client, false);
            case "identity" -> inventory(client, true);
            case "motion" -> motion(client);
            case "vitals" -> vitals(client);
            case "vectors" -> vectors(client);
            case "mixed", "full" -> mixed(client);
            case "pending", "gated" -> pending(client);
            case "admission" -> admission(client);
            case "wide" -> wide(client);
            case "backlog" -> backlog(client);
            case "scopes" -> scopes(client);
            case "network" -> network(client);
            case "replacement" -> replacement(client);
            case "peer_history" -> peerHistory(client);
            default -> throw new AssertionError("Unknown snapshot case");
        }
        if (full) System.out.println("full passed with " + Trace.total(0) + " live callbacks on the packaged bridge");
        else System.out.println(args[0] + " passed with " + transitions + " native entries");
    }
}
