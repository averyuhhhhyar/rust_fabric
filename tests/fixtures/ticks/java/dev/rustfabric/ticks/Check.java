package dev.rustfabric.ticks;

import java.util.SplittableRandom;
import java.util.concurrent.atomic.AtomicLong;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.inventory.CreativeModeInventoryScreen;
import net.minecraft.client.gui.screens.inventory.InventoryScreen;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.BlockPos;
import net.minecraft.server.MinecraftServer;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.Level;

import static net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.*;
import static net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents.*;

public final class Check {
    // The checked harness injects this counter immediately before dispatch
    // in a copy of the generated Java. Production and benchmark JARs omit it.
    static final AtomicLong transitions = new AtomicLong();

    private static void check(boolean pass, String message) {
        if (!pass) throw new AssertionError(message);
    }

    private static void tick(Minecraft client) {
        END_CLIENT_TICK.handler().onEndTick(client);
    }

    private static void counts(long transitionsExpected, long... listeners) {
        check(transitions.get() == transitionsExpected,
            "expected " + transitionsExpected + " native entries, got " + transitions);
        for (int i = 0; i < listeners.length; ++i) {
            long actual = Trace.hits(i);
            check(actual == listeners[i], "listener " + i + " expected " + listeners[i] + ", got " + actual);
        }
    }

    private static void entry(Minecraft client) {
        for (int i = 0; i < 100; ++i) tick(client);
        counts(0, 0);
        client.gui.screen = new InventoryScreen();
        tick(client);
        for (int i = 0; i < 100; ++i) {
            client.gui.screen = new InventoryScreen();
            tick(client);
        }
        counts(1, 1);
        client.gui.screen = null;
        tick(client);
        client.gui.screen = new InventoryScreen();
        tick(client);
        counts(2, 2);
        client.player = null;
        client.level = null;
        tick(client);
        counts(2, 2);
        client.player = new LocalPlayer(7);
        client.level = new ClientLevel();
        tick(client);
        client.player = new LocalPlayer(7);
        tick(client);
        client.level = new ClientLevel();
        tick(client);
        counts(5, 5);
    }

    private static void history(Minecraft client) {
        var random = new SplittableRandom(8251661);
        long[] expected = new long[7];
        boolean before = false, previousInput = false;
        int last = 0;
        long entries = 0;
        var p = client.player;
        for (int n = 1; n <= 4096; ++n) {
            long prior = java.util.Arrays.stream(expected).sum();
            if (n % 3 == 1 && n > 1 && (last == 0 || n - last >= 5) && expected[0] < 2) {
                ++expected[0];
                last = n;
            }
            int slot = random.nextInt(5);
            long block = random.nextInt(-2, 3);
            long chunk = random.nextBoolean() ? Long.MIN_VALUE : Long.MAX_VALUE;
            if (n > 1) {
                if (slot != p.inventory.slot) ++expected[1];
                if (block != p.block.asLong()) ++expected[2];
                if (chunk != p.chunk.pack()) ++expected[3];
            }
            p.inventory.slot = slot;
            p.block = new BlockPos(block);
            p.chunk = new ChunkPos(chunk);
            p.sneak = random.nextBoolean();
            if (p.sneak == previousInput && p.sneak != before) {
                ++expected[p.sneak ? 4 : 5];
                ++expected[6];
                before = p.sneak;
            }
            previousInput = p.sneak;
            tick(client);
            if (prior != java.util.Arrays.stream(expected).sum()) ++entries;
            if (n % 64 == 0) counts(entries, expected);
        }
        check(p.sneakReads == 4096, "duplicate predicate evaluation");
    }

    private static void changes(Minecraft client) {
        var p = client.player;
        tick(client);
        counts(0, 0, 0, 0, 0, 0, 0, 0);
        p.inventory.slot = 1;
        p.block = new BlockPos(Long.MIN_VALUE);
        p.chunk = new ChunkPos(Long.MAX_VALUE);
        // The getter returns 1, but a second read would see 2. Both listeners
        // should observe 1 now and then see the transition to 2 next tick.
        p.inventory.onRead = () -> p.inventory.slot = 2;
        tick(client);
        counts(1, 1, 1, 1, 1, 1, 1, 1);
        tick(client);
        counts(2, 2, 1, 1, 2, 1, 1, 1);
        // Listener 0 commits 3 before a block getter fires another tick.
        // That nested tick sees 2 and only listener 0 has changed. Listener 3
        // must still get the outer sample of 3 when the getter returns.
        p.inventory.slot = 3;
        p.onBlock = () -> {
            p.inventory.slot = 2;
            tick(client);
            counts(3, 3, 1, 1, 2, 1, 1, 1);
        };
        tick(client);
        counts(4, 4, 1, 1, 3, 1, 1, 1);
        tick(client);
        counts(5, 4, 1, 1, 4, 1, 1, 1);
        check(p.inventory.reads == 6 && p.blockReads == 6, "expected one read per tick");
        check(p.chunkReads == 2, "completed listeners still read chunk positions");
    }

    private static void dynamic(Minecraft client) {
        client.player.sneak = true;
        tick(client);
        counts(1, 1, 0);
        // The late listener sees its own initial false state.
        tick(client);
        tick(client);
        counts(2, 1, 1);
        client.player.sprint = true;
        tick(client);
        counts(3, 1, 1);
        for (int n = 2; n < 137; ++n) check(Trace.hits(n) == 1, "late listener " + n);
        client.player.sneak = false;
        client.player.sprint = false;
        tick(client);
        client.player.sneak = true;
        tick(client);
        counts(4, 2, 2);
        check(client.gui.reads == 0, "inactive screen listener sampled the GUI");
    }

    private static void nested(Minecraft client) {
        client.player.sneak = true;
        client.onRead = () -> {
            client.player.sneak = false;
            client.player.sprint = true;
            tick(client);
        };
        tick(client);
        counts(2);
        for (int n = 0; n < 1024; ++n) check(Trace.hits(n) == 1, "nested listener " + n);
        check(client.player.sneakReads == 2 && client.player.sprintReads == 2, "shared test cache");
    }

    private static void predicate(Minecraft client) {
        var p = client.player;
        p.sneak = true;
        // The outer adapter has already written the second word and memoized
        // sneaking when the sprint getter reenters with opposite predicates.
        p.onSprint = () -> {
            p.sneak = false;
            p.sprint = true;
            tick(client);
            p.sneak = true;
            p.sprint = false;
        };
        tick(client);
        counts(2);
        check(p.sneakReads == 2 && p.sprintReads == 2, "reentered predicate cache");
        for (int n = 0; n < 192; ++n) check(Trace.hits(n) == 1, "outer listener " + n);
        for (int n = 192; n < 257; ++n) check(Trace.hits(n) == 0, "premature listener " + n);
        p.onSprint = () -> { throw new IllegalStateException("deliberate getter failure"); };
        try {
            tick(client);
            throw new AssertionError("Expected predicate exception");
        } catch (IllegalStateException expected) {
            check(expected.getMessage().equals("deliberate getter failure"), expected.toString());
        }
        counts(2);
        tick(client);
        counts(3);
        for (int n = 192; n < 257; ++n) check(Trace.hits(n) == 1, "late listener " + n);
    }

    private static void repeated(Minecraft client) {
        var p = client.player;
        p.sneak = true;
        // The sprint getter mutates the player between two references
        // to sneaking. Both must use the first observation.
        p.onSprint = () -> p.sneak = false;
        tick(client);
        counts(0, 0, 0);
        check(p.sneakReads == 1 && p.sprintReads == 1, "single predicate cache");
        tick(client);
        counts(0, 0, 0);
        check(p.sneakReads == 2 && p.sprintReads == 1, "short circuit after reset");

        // A nested match grows the registry. Neither the new slot nor
        // the nested getter cache belongs to the suspended outer frame.
        p.sneak = true;
        p.onSprint = () -> {
            p.sprint = true;
            tick(client);
            p.sneak = p.sprint = false;
            tick(client);
        };
        tick(client);
        counts(1, 1, 0);
        check(p.sneakReads == 5 && p.sprintReads == 3, "repeated nested predicate");
        p.sneak = true;
        tick(client);
        counts(2, 1, 1);
        check(p.sneakReads == 6 && p.sprintReads == 4, "grown predicate cache");
    }

    private static void limit(Minecraft client, boolean once) {
        var p = client.player;
        p.sprint = true;
        p.onSprint = () -> tick(client);
        tick(client);
        counts(1, 1);
        check(p.sprintReads == 2, "the getter did not reenter");
        tick(client);
        tick(client);
        counts(1, 1);
        tick(client);
        long expected = once ? 1L : 2L;
        counts(expected, expected);
    }

    private static void phase(Minecraft client) {
        var p = client.player;
        tick(client);                     // 1. Off phase, initially false.
        p.onSprint = () -> {
            tick(client);                 // 3. Off phase, still false.
            p.sprint = true;
        };
        tick(client);                     // 2. Due. Read completes after 3.
        counts(1, 1);
        p.sprint = false;
        tick(client);                     // 4. Due. True to false.
        counts(2, 2);
    }

    private static void exit(Minecraft client) {
        client.player.sprint = true;
        tick(client);
        client.player = null;
        tick(client);
        client.player = new LocalPlayer(8);
        tick(client);
        client.player.sprint = true;
        tick(client);
        client.player = new LocalPlayer(9);
        tick(client);
        counts(0, 0); // Losing or replacing the player resets the edge.
        client.player.sprint = true;
        tick(client);
        client.player.sprint = false;
        tick(client);
        counts(1, 1);
        var old = client.player;
        old.sprint = true;
        old.onSprint = () -> {
            client.player = new LocalPlayer(10);
            tick(client);
        };
        tick(client);
        tick(client);
        counts(1, 1); // Finishing the old session must not arm a new exit.
        client.player.sprint = true;
        tick(client);
        client.player.sprint = false;
        tick(client);
        counts(2, 2);
    }

    private static void sparse(Minecraft client) {
        tick(client);
        counts(0);
        client.player.sneak = true;
        tick(client);
        counts(1);
        check(Trace.hits(1023) == 1, "single eligible slot in last mask word");
        client.player.sneak = false;
        for (int n = 0; n < 100; ++n) tick(client);
        counts(1);
        for (int n = 0; n < 1023; ++n) check(Trace.hits(n) == 0, "stale mask bit " + n);
        check(Trace.hits(1023) == 1, "stale overflow word");
    }

    private static void snapshot(Minecraft client) {
        client.player.sneak = true;
        client.onRead = () -> {
            client.player = new LocalPlayer(99);
            client.level = null;
        };
        tick(client);
        counts(1, 1, 1);
        tick(client);
        counts(2, 2, 1);
    }

    private static void parallel(Minecraft client) {
        client.player.sneak = true;
        tick(client);
        counts(1, 1, 0);
        client.player.sprint = true;
        for (int i = 0; i < 256; ++i) tick(client);
        counts(257, 257, 256);
    }

    private static void guards(Minecraft client) {
        client.gui.screen = new CreativeModeInventoryScreen();
        tick(client);
        counts(1, 1, 0);
        client.level.key = Level.NETHER;
        tick(client);
        client.level.key = Level.OVERWORLD;
        client.player.water = true;
        tick(client);
        client.player.water = false;
        client.focused = false;
        tick(client);
        counts(1, 1, 0);
        client.singleplayer = false;
        tick(client);
        tick(client);
        counts(2, 1, 1);
        check(client.gui.reads == 1, "rejected guards sampled the GUI");

        client.focused = client.singleplayer = true;
        client.gui.screen = null;
        tick(client);
        counts(2, 1, 1);
        check(client.gui.reads == 2, "null screen sampled twice");

        // The nested tick sees no screen. Both outer tests must use
        // the original creative screen even though the getter changed it.
        client.gui.screen = new CreativeModeInventoryScreen();
        client.gui.onRead = () -> {
            client.gui.screen = null;
            tick(client);
            counts(2, 1, 1);
        };
        tick(client);
        counts(3, 2, 1);
        check(client.gui.reads == 4, "nested screen samples");

        client.gui.screen = new InventoryScreen();
        var failure = new IllegalStateException("deliberate screen failure");
        client.gui.onRead = () -> { throw failure; };
        try {
            tick(client);
            throw new AssertionError("Expected screen exception");
        } catch (IllegalStateException expected) {
            check(expected == failure, expected.toString());
        }
        counts(3, 2, 1);
        tick(client);
        counts(4, 3, 1);
        check(client.gui.reads == 6, "screen sample after failure");
    }

    private static void shared(Minecraft client) {
        var level = client.level;
        client.onRead = () -> { if (client.reads > 1) client.singleplayer = false; };
        level.onDimension = () -> level.key = Level.NETHER;
        tick(client);
        counts(1, 1, 0, 1, 0);
        check(client.reads == 1 && level.reads == 1, "connection and dimension sampled twice");
        tick(client);
        counts(2, 1, 1, 1, 1);
        client.level = null;
        tick(client);
        counts(2, 1, 1, 1, 1);
        check(client.reads == 2 && level.reads == 2, "getter called without a world");

        client.level = level;
        level.key = Level.OVERWORLD;
        client.singleplayer = true;
        client.onRead = null;
        level.onDimension = () -> {
            level.key = Level.NETHER;
            client.singleplayer = false;
            tick(client);
        };
        tick(client);
        counts(4, 2, 2, 2, 2);
        check(client.reads == 4 && level.reads == 4, "nested dimension sample");
    }

    private static void awaitReady(int expected) throws InterruptedException {
        long start = System.nanoTime();
        while (Trace.submit(-1) != expected) {
            check(System.nanoTime() - start < 5_000_000_000L, "completion deadline");
            Thread.sleep(1L);
        }
    }

    private static void readyRoutes(Minecraft client) throws InterruptedException {
        var tick = START_CLIENT_TICK.handler();
        for (int n = 0; n < 512; ++n) tick.onStartTick(client);
        counts(0, 0);

        Trace.submit(0);
        awaitReady(1);
        client.onRead = () -> tick.onStartTick(client);
        tick.onStartTick(client);
        client.onRead = null;
        counts(4, 4);

        Trace.submit(2);
        awaitReady(0);
        tick.onStartTick(client);
        counts(5, 4);
        Trace.submit(1);
        awaitReady(2);
        tick.onStartTick(client);
        counts(6, 4);
        for (int slot = 1; slot < 1024; ++slot) {
            // Prefixes were 1, 64, 65 and 1024. Only ordinary registrations
            // run when both queues are empty. The last tick has only RIGHT.
            int left = slot < 64 ? 3 : slot == 64 ? 2 : 1;
            int expected = switch (slot % 3) {
                case 0 -> left;
                case 1 -> left + 2;
                default -> 1;
            };
            check(Trace.hits(slot) == expected, "ready route " + slot);
        }
    }

    private static void ready() throws InterruptedException {
        var tick = END_SERVER_TICK.handler();
        var server = new MinecraftServer();
        for (int n = 0; n < 512; ++n) tick.onEndTick(server);
        counts(0, 0, 0, 0, 0);
        Trace.submit(0);
        Trace.submit(0);
        awaitReady(1);
        Trace.submit(2);
        for (int n = 0; n < 512; ++n) tick.onEndTick(server);
        counts(0, 0, 0, 0, 0);
        Trace.submit(1);
        awaitReady(2);
        tick.onEndTick(server);
        counts(1, 0, 1, 0, 1);
        Trace.submit(0);
        Trace.submit(1);
        awaitReady(3);
        tick.onEndTick(server);
        for (int n = 0; n < 512; ++n) tick.onEndTick(server);
        counts(2, 1, 2, 1, 2);
        Trace.submit(3);
        awaitReady(1);
        tick.onEndTick(server);
        for (int n = 0; n < 512; ++n) tick.onEndTick(server);
        counts(3, 2, 2, 1, 2, 1);
    }

    private static void serverGuard() throws InterruptedException {
        var tick = END_SERVER_TICK.handler();
        var a = new MinecraftServer();
        var b = new MinecraftServer();
        ServerGuard.check = server -> false;
        for (int i = 0; i < 512; ++i) {
            tick.onEndTick(a);
            tick.onEndTick(b);
        }
        counts(0, 0, 0, 0, 0, 0, 0, 0);
        check(ServerGuard.calls == 1024, "idle server checks");

        ServerGuard.check = server -> {
            check(server == a, "wrong outer server");
            ServerGuard.check = nested -> nested == a;
            // Nested delivery grows the table beyond a word. The outer
            // invocation keeps the registration prefix it started with.
            tick.onEndTick(a);
            return true;
        };
        tick.onEndTick(a);
        counts(2, 0, 0, 0, 0, 0, 2, 0);
        tick.onEndTick(b);
        tick.onEndTick(a);
        counts(3, 0, 0, 0, 0, 0, 3, 65);
        check(ServerGuard.calls == 1028, "one server check per invocation");

        var failure = new IllegalStateException("server predicate");
        ServerGuard.check = server -> { throw failure; };
        try {
            tick.onEndTick(a);
            throw new AssertionError("missing predicate exception");
        } catch (IllegalStateException expected) {
            check(expected == failure, "wrong predicate exception");
        }
        ServerGuard.check = server -> server == a;
        Trace.submit(1);
        awaitReady(2);
        tick.onEndTick(b);
        counts(4, 0, 1, 0, 1, 0, 3, 65);
        Trace.submit(0);
        awaitReady(1);
        tick.onEndTick(a);
        counts(5, 1, 1, 1, 1, 0, 4, 130);
        tick.onEndTick(b);
        counts(5, 1, 1, 1, 1, 0, 4, 130);
        check(ServerGuard.calls == 1032, "wrong shared predicate count");
    }

    private static void servers() throws InterruptedException {
        var tick = START_SERVER_TICK.handler();
        var a = new MinecraftServer();
        var b = new MinecraftServer();
        tick.onStartTick(a);
        tick.onStartTick(b);
        tick.onStartTick(a);
        tick.onStartTick(b);
        tick.onStartTick(a);
        counts(4, 2, 2);
        var workers = new Thread[4];
        for (int i = 0; i < workers.length; ++i) {
            workers[i] = Thread.ofPlatform().start(() -> {
                var server = new MinecraftServer();
                for (int n = 0; n < 1000; ++n) tick.onStartTick(server);
            });
        }
        for (var worker : workers) worker.join();
        counts(2008, 2002, 6);
    }

    public static void main(String[] args) throws Exception {
        var mod = new TickChecksClient();
        mod.onInitializeClient();
        mod.onInitializeClient();
        String mode = args[0];
        boolean start = mode.equals("ready_routes");
        check(START_CLIENT_TICK.registered() == start, "active start event");
        boolean server = mode.equals("servers") || mode.equals("ready") || mode.equals("server_guard");
        check(END_CLIENT_TICK.registered() == (!start && !server), "active client event");
        check(START_SERVER_TICK.registered() == mode.equals("servers"), "active server start");
        check(END_SERVER_TICK.registered() == (server && !mode.equals("servers")), "active server end");
        var client = new Minecraft();
        switch (mode) {
            case "entry" -> entry(client);
            case "history" -> history(client);
            case "changes" -> changes(client);
            case "dynamic" -> dynamic(client);
            case "nested" -> nested(client);
            case "predicate" -> predicate(client);
            case "repeated" -> repeated(client);
            case "once", "cooldown" -> limit(client, mode.equals("once"));
            case "phase" -> phase(client);
            case "exit" -> exit(client);
            case "sparse" -> sparse(client);
            case "snapshot" -> snapshot(client);
            case "parallel" -> parallel(client);
            case "guards" -> guards(client);
            case "shared" -> shared(client);
            case "servers" -> servers();
            case "server_guard" -> serverGuard();
            case "ready" -> ready();
            case "ready_routes" -> readyRoutes(client);
            default -> throw new AssertionError(mode);
        }
        System.out.println(mode + " passed with " + transitions + " native entries");
    }
}
