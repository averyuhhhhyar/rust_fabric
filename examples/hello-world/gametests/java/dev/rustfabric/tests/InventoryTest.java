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
        world.getServer().runCommand("item replace entity @a hotbar.3 with minecraft:diamond 3");
        world.getServer().runCommand("item replace entity @a inventory.0 with minecraft:apple 1");
        context.waitFor(client -> {
            if (client.player == null) return false;
            var inventory = client.player.getInventory();
            var stack = inventory.getItem(3);
            return stack.is(Items.DIAMOND) && stack.getCount() == 3 && inventory.getItem(9).is(Items.APPLE);
        });
        context.waitForScreen(null);
        context.waitTicks(20);
    }

    private static void open(ClientGameTestContext context, long expected) {
        checkDispatches(expected - 1);
        context.runOnClient(client -> client.gui.setScreen(new InventoryScreen(client.player)));
        context.waitForScreen(InventoryScreen.class);
        context.waitTicks(6);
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
            ClientTickEvents.END_CLIENT_TICK.register(c -> ticks.incrementAndGet());
            return DISPATCHES.get();
        });
        TestWorldSave save;
        try (var world = context.worldBuilder().create()) {
            save = world.getWorldSave();
            prepare(context, world);
            open(context, 1);
            open(context, 2);
        }
        context.waitFor(client -> client.level == null && client.player == null);
        context.waitTicks(8);
        checkDispatches(2);
        try (var world = save.open()) {
            prepare(context, world);
            open(context, 3);
        }
        checkDispatches(3);
        context.runOnClient(client -> {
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
