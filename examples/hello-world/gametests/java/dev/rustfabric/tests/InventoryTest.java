package dev.rustfabric.tests;

import java.util.concurrent.atomic.AtomicLong;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.gametest.v1.world.TestWorldSave;
import net.minecraft.client.gui.screens.inventory.InventoryScreen;
import net.minecraft.world.item.Items;

public final class InventoryTest implements FabricClientGameTest {
    private static final boolean BASELINE = "1".equals(System.getenv("RUST_FABRIC_INVENTORY_BASELINE"));
    private static final AtomicLong DISPATCHES = new AtomicLong();
    private static final AtomicLong SNAPSHOTS = new AtomicLong();
    private static final AtomicLong REGISTRATIONS = new AtomicLong();

    private static final AtomicLong SCREENS = new AtomicLong();
    private static final AtomicLong INVENTORIES = new AtomicLong();
    private static volatile Thread dispatchThread;

    // Client thread only. Arm each expected entry in the same action that
    // opens the screen. The observer runs after the packaged mod's listener.
    private static long expectedEntries;

    private static void checkTick(long tick, long initial) {
        if (expectedEntries < 0) return;
        long calls = DISPATCHES.get() - initial;
        long captures = SNAPSHOTS.get();
        if (calls != (BASELINE ? tick : expectedEntries) || captures != expectedEntries) {
            throw new AssertionError("At end tick " + tick + ", expected " + expectedEntries
                    + " inventory entries, got " + calls + " dispatches and " + captures + " snapshots");
        }
    }

    // This listener runs inline on the client. Count only getters entered
    // while its Rust dispatch is active. Ignore unrelated game and server reads.
    public static void observeDispatch() {
        if (dispatchThread != null) throw new AssertionError("Unexpected nested HelloWorld dispatch");
        dispatchThread = Thread.currentThread();
        DISPATCHES.incrementAndGet();
    }

    public static void finishDispatch() {
        dispatchThread = null;
    }

    public static void observeScreenRead() {
        if (Thread.currentThread() == dispatchThread) SCREENS.incrementAndGet();
    }

    public static void observePlayerRead() {
        if (Thread.currentThread() == dispatchThread) INVENTORIES.incrementAndGet();
    }

    public static void observeSnapshot() {
        if ((Thread.currentThread() == dispatchThread) != BASELINE) {
            throw new AssertionError("Inventory encoder called at the wrong stage");
        }
        SNAPSHOTS.incrementAndGet();
    }

    public static void observeRegistrationCall() {
        REGISTRATIONS.incrementAndGet();
    }

    private static void checkDispatches(long expected) {
        if (SNAPSHOTS.get() != expected) throw new AssertionError("Wrong number of inventory reads");
        if (BASELINE) return;
        long actual = DISPATCHES.get();
        if (actual != expected) {
            throw new AssertionError("Expected " + expected + " inventory entries, got " + actual);
        }
    }

    private static void prepare(ClientGameTestContext context, TestSingleplayerContext world) {
        world.getConnection().waitForChunksRender();
        world.getServer().runCommand("clear @a");
        context.waitFor(client -> {
            if (client.player == null) return false;
            var inventory = client.player.getInventory();
            for (int i = 0; i < inventory.getContainerSize(); ++i) {
                if (!inventory.getItem(i).isEmpty()) return false;
            }
            return true;
        });
        context.waitForScreen(null);
        context.waitTicks(20);
    }

    private static void fill(ClientGameTestContext context, TestSingleplayerContext world,
                             int diamonds, int appleSlot) {
        var server = world.getServer();
        server.runCommand("item replace entity @a hotbar.3 with minecraft:diamond " + diamonds);
        server.runCommand("item replace entity @a inventory." + appleSlot + " with minecraft:apple 1");
        context.waitFor(client -> {
            if (client.player == null) return false;
            var inventory = client.player.getInventory();
            var stack = inventory.getItem(3);
            return stack.is(Items.DIAMOND) && stack.getCount() == diamonds
                    && inventory.getItem(9 + appleSlot).is(Items.APPLE)
                    && (appleSlot == 0 || inventory.getItem(9).isEmpty());
        });
    }

    private record Counts(long ticks, long dispatches, long snapshots) {
        static Counts read(AtomicLong ticks) {
            return new Counts(ticks.get(), DISPATCHES.get(), SNAPSHOTS.get());
        }

        void checkReconnect(Counts after) {
            long elapsed = after.ticks - ticks;
            long calls = after.dispatches - dispatches;
            long captures = after.snapshots - snapshots;
            if (elapsed <= 0 || calls != (BASELINE ? elapsed : 0) || captures != 0) {
                throw new AssertionError("Unexpected reconnect counts " + this + " to " + after);
            }
            System.out.println("Reconnect Fabric ticks=" + elapsed + ", native event dispatches=" + calls
                    + ", inventory transfers=" + captures);
        }
    }

    private static void open(ClientGameTestContext context, long expected) {
        checkDispatches(expected - 1);
        context.runOnClient(client -> {
            expectedEntries = expected;
            client.gui.setScreen(new InventoryScreen(client.player));
        });
        context.waitForScreen(InventoryScreen.class);
        context.waitTicks(6);
        checkDispatches(expected);
    }

    private static void resizeAndClose(ClientGameTestContext context, long expected) {
        context.waitForScreen(InventoryScreen.class);
        checkDispatches(expected);
        context.runOnClient(client -> {
            var window = client.getWindow();
            client.gui.screen().resize(window.getGuiScaledWidth() - 8, window.getGuiScaledHeight() - 8);
        });
        context.waitTicks(4);
        context.runOnClient(client -> client.resizeGui());
        context.waitForScreen(InventoryScreen.class);
        context.waitTicks(6);
        checkDispatches(expected);
        context.setScreen(() -> null);
        context.waitForScreen(null);
        context.waitTicks(12);
        checkDispatches(expected);
    }

    @Override
    public void runTest(ClientGameTestContext context) {
        var ticks = new AtomicLong();
        long initial = context.computeOnClient(client -> {
            SCREENS.set(0);
            INVENTORIES.set(0);
            expectedEntries = 0;
            long start = DISPATCHES.get();
            ClientTickEvents.END_CLIENT_TICK.register(c -> checkTick(ticks.incrementAndGet(), start));
            return start;
        });
        TestWorldSave save;
        Counts beforeDisconnect;
        try (var world = context.worldBuilder().create()) {
            save = world.getWorldSave();
            prepare(context, world);
            fill(context, world, 3, 0);
            open(context, 1);
            // Neither a changed stack nor a moved item is a new screen entry.
            world.getServer().runCommand("clear @a minecraft:apple");
            fill(context, world, 5, 1);
            resizeAndClose(context, 1);
            open(context, 2);
            resizeAndClose(context, 2);
            beforeDisconnect = context.computeOnClient(client -> Counts.read(ticks));
        }
        context.waitFor(client -> client.level == null && client.player == null);
        context.waitTicks(8);
        checkDispatches(2);
        try (var world = save.open()) {
            prepare(context, world);
            beforeDisconnect.checkReconnect(context.computeOnClient(client -> Counts.read(ticks)));
            // The new player's empty inventory must replace the previous snapshot.
            open(context, 3);
            resizeAndClose(context, 3);
        }
        checkDispatches(3);
        context.runOnClient(client -> {
            expectedEntries = -1;
            if (ticks.get() < 100) throw new AssertionError("Missing idle and held-inventory ticks");
            long nativeCalls = DISPATCHES.get() - initial;
            if (nativeCalls != (BASELINE ? ticks.get() : 3L)) {
                throw new AssertionError("Unexpected dispatch count " + nativeCalls + " for " + ticks + " ticks");
            }
            if (REGISTRATIONS.get() != (BASELINE ? 0L : 2L)) {
                throw new AssertionError("Unexpected registration transitions " + REGISTRATIONS);
            }
            if (SCREENS.get() != (BASELINE ? ticks.get() : 0L)
                    || INVENTORIES.get() != (BASELINE ? 3L : 0L)) {
                throw new AssertionError("Wrong getter counts " + SCREENS + ", " + INVENTORIES);
            }
            System.out.println("Observed Fabric ticks=" + ticks + ", native event dispatches=" + nativeCalls
                    + ", registration calls=" + REGISTRATIONS + ", inventory transfers=" + SNAPSHOTS
                    + ", in-dispatch screen reads=" + SCREENS + ", in-dispatch inventory reads=" + INVENTORIES);
        });
        System.out.println("RUST_FABRIC_INVENTORY_TEST_COMPLETE");
    }
}
