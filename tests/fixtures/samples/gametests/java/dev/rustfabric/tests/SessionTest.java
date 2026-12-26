package dev.rustfabric.tests;

import dev.rustfabric.samples.Trace;
import java.util.concurrent.atomic.AtomicIntegerArray;
import net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationConnectionEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.networking.v1.ServerConfigurationConnectionEvents;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.gametest.v1.world.TestWorldSave;

public final class SessionTest implements FabricClientGameTest {
    private final AtomicIntegerArray deliveries = new AtomicIntegerArray(10);
    private final AtomicIntegerArray offOwner = new AtomicIntegerArray(10);

    private void delivery(int slot, String event, boolean onOwner) {
        deliveries.incrementAndGet(slot);
        if (!onOwner) offOwner.incrementAndGet(slot);
        System.out.println(event + " thread=" + Thread.currentThread().getName() + " owner=" + onOwner);
    }

    private void checkDelivery(int session) {
        for (int slot = 0; slot < deliveries.length(); ++slot) {
            if (deliveries.get(slot) != session || Trace.total(6 + slot) != session
                    || Trace.total(16 + slot) != offOwner.get(slot)) {
                throw new AssertionError("Wrong delivery or live access for event " + slot
                    + " on connection " + session);
            }
        }
        System.out.println("Verified callback affinity on connection " + session);
    }

    // Test-only inspection of an existing token after the listener ran.
    // The public API intentionally keeps this integer out of user futures.
    private static long token(net.minecraft.client.Minecraft client) {
        try {
            var type = Class.forName("dev.rustfabric.samples.NativeBridge$Session");
            var current = type.getDeclaredMethod("current", Object.class, Object.class);
            var token = type.getDeclaredField("token");
            current.setAccessible(true);
            token.setAccessible(true);
            return token.getLong(current.invoke(null, client, client.getConnection()));
        } catch (ReflectiveOperationException error) {
            throw new AssertionError(error);
        }
    }

    private static void expect(int starts, int drops) {
        if (Trace.total(0) != starts || Trace.total(1) != drops
                || Trace.total(2) != 1 || Trace.total(3) != 0) {
            throw new AssertionError("Wrong worker lifetimes " + Trace.total(0) + "/" + Trace.total(1)
                + " and " + Trace.total(2) + "/" + Trace.total(3));
        }
    }

    private static void connected(ClientGameTestContext context, TestSingleplayerContext world, int session) {
        world.getConnection().waitForChunksRender();
        context.waitFor(client -> client.player != null && Trace.total(0) >= session && Trace.total(2) > 0);
        context.waitTicks(15);
        expect(session, session - 1);
    }

    private static void disconnected(ClientGameTestContext context, int session) {
        context.waitFor(client -> client.player == null && client.level == null);
        System.out.println("Session " + session + " level cleared, starts=" + Trace.total(0)
            + " drops=" + Trace.total(1) + " unscoped=" + Trace.total(2));
        context.waitFor(client -> Trace.total(1) >= session);
        context.waitTicks(10);
        expect(session, session);
        if (Trace.total(4) != session || Trace.total(5) != session) {
            throw new AssertionError("Missing disconnect observer " + session);
        }
        System.out.println("Delivered local and ordinary disconnect " + session);
    }

    @Override
    public void runTest(ClientGameTestContext context) {
        context.runOnClient(client -> {
            var owner = Thread.currentThread();
            ClientConfigurationConnectionEvents.INIT.register((listener, source) ->
                delivery(0, "client config init", source.isSameThread()));
            ClientConfigurationConnectionEvents.START.register((listener, source) ->
                delivery(1, "client config start", source.isSameThread()));
            ClientConfigurationConnectionEvents.COMPLETE.register((listener, source) ->
                delivery(2, "client config complete", source.isSameThread()));
            ClientPlayConnectionEvents.INIT.register((listener, source) ->
                delivery(3, "client play init", source.isSameThread()));
            ClientPlayConnectionEvents.JOIN.register((listener, sender, source) ->
                delivery(4, "client play join", source.isSameThread()));
            ServerConfigurationConnectionEvents.BEFORE_CONFIGURE.register((listener, source) ->
                delivery(5, "server before config", source.isSameThread()));
            ServerConfigurationConnectionEvents.CONFIGURE.register((listener, source) ->
                delivery(6, "server config", source.isSameThread()));
            ServerPlayConnectionEvents.INIT.register((listener, source) ->
                delivery(7, "server play init", source.isSameThread()));
            ServerPlayConnectionEvents.JOIN.register((listener, sender, source) ->
                delivery(8, "server play join", source.isSameThread()));
            var disconnects = new java.util.concurrent.atomic.AtomicInteger();
            ClientPlayConnectionEvents.DISCONNECT.register((listener, source) -> {
                delivery(9, "client play disconnect", source.isSameThread());
                if (client != source) throw new AssertionError("Disconnect owner");
                System.out.println("Client disconnect " + disconnects.incrementAndGet()
                    + " thread=" + Thread.currentThread().getName() + " starts=" + Trace.total(0)
                    + " drops=" + Trace.total(1));
            });
            ClientLifecycleEvents.CLIENT_STOPPING.register(source -> {
                if (owner != Thread.currentThread() || client != source || disconnects.get() != 2) {
                    throw new AssertionError("Stop owner or disconnect count");
                }
                // This fixture's pending future owns only a counter. Its
                // destructor needs neither the JVM nor the game thread.
                long start = System.nanoTime();
                while (Trace.total(3) == 0 && System.nanoTime() - start < 5_000_000_000L) {
                    java.util.concurrent.locks.LockSupport.parkNanos(1_000_000L);
                }
                if (Trace.total(3) != 1) throw new AssertionError("Unscoped worker survived stop");
                System.out.println("RUST_FABRIC_SESSIONS_STOP disconnects=2 unscoped_cancelled=1");
            });
        });
        long first;
        TestWorldSave save;
        try (var world = context.worldBuilder().create()) {
            save = world.getWorldSave();
            connected(context, world, 1);
            first = context.computeOnClient(SessionTest::token);
            System.out.println("First session token " + first);
        }
        disconnected(context, 1);
        checkDelivery(1);
        try (var world = save.open()) {
            connected(context, world, 2);
            long second = context.computeOnClient(SessionTest::token);
            if (first <= 0 || second <= first) throw new AssertionError("Reused session token");
            System.out.println("Observed client session tokens " + first + " and " + second);
        }
        disconnected(context, 2);
        checkDelivery(2);
        System.out.println("RUST_FABRIC_SESSIONS_OK scoped=2 cancelled=2 unscoped=1");
    }
}
