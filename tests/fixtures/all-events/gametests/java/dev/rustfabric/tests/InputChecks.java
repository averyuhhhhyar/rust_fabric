package dev.rustfabric.tests;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.CharacterEvent;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.input.MouseButtonInfo;
import net.minecraft.network.chat.Component;

public final class InputChecks implements FabricClientGameTest {
    // Only the test thread's runOnClient block enables recording. Other event
    // dispatchers may run concurrently, including during resource loading.
    private record Recording(Screen screen, List<Integer> entries) {}
    private static final ThreadLocal<Recording> RECORDING = new ThreadLocal<>();

    private static final String NETWORK_MODE = System.getenv("RUST_FABRIC_NETWORK_EVENTS");

    public static void enter(int id, Object first) {
        if (NETWORK_MODE != null) NetworkChecks.enter(id & Integer.MAX_VALUE);
        InvokerChecks.enter(id);
        WorldChecks.enter(id);
        if (!(first instanceof Screen)) return;
        var recording = RECORDING.get();
        if (recording != null && recording.screen() == first) recording.entries().add(id);
    }

    @Override
    public void runTest(ClientGameTestContext context) {
        if (NETWORK_MODE != null && !"loopback".equals(NETWORK_MODE)) {
            throw new AssertionError("Unknown network test");
        }
        try (var world = context.worldBuilder().create()) {
            world.getConnection().waitForChunksRender();
            context.waitTicks(5);
            WorldChecks.run(context, world);
            TransitionChecks.run(context, world);
            System.out.println("RUST_FABRIC_INVOKERS_BEGIN");
            world.getServer().runOnServer(ServerInvokerChecks::run);
            context.runOnClient(InvokerChecks::run);
            context.runOnClient(client -> {
                if (!client.isSameThread()) throw new AssertionError("Screen input off the client thread");
                // These screens are never shown. Probe the real Fabric invokers
                // directly and distinguish them from passive gameplay above.
                var first = new Screen(Component.literal("first")) {};
                var second = new Screen(Component.literal("second")) {};
                first.init(320, 240);
                System.out.println("RUST_FABRIC_INPUT_BEGIN");
                var ids = exercise(first);
                System.out.println("RUST_FABRIC_INPUT_IDS " + ids);
                second.init(300, 220);
                if (!ids.equals(exercise(second))) throw new AssertionError("Changed routes on second screen");
                first.resize(400, 300);
                if (!ids.equals(exercise(first))) throw new AssertionError("Lost input callback during resize");
                first.resize(320, 240);
                if (!ids.equals(exercise(first))) throw new AssertionError("Duplicated input callback after resize");
                if (!ids.equals(exercise(second))) throw new AssertionError("Other screen callbacks changed");
                System.out.println("RUST_FABRIC_INPUT_END routes=" + ids.size() + " passes=5");
            });
        }
        if (NETWORK_MODE != null) {
            context.waitFor(client -> client.level == null && client.player == null, 300);
            NetworkChecks.run(context);
        }
        System.out.println("RUST_FABRIC_CLIENT_OK");
    }

    private static List<Integer> exercise(Screen screen) {
        var entries = new ArrayList<Integer>();
        RECORDING.set(new Recording(screen, entries));
        try {
            keyboard(screen);
            mouse(screen);
            if (entries.size() != 21 || new HashSet<>(entries).size() != 21) {
                throw new AssertionError("Expected one native dispatch per input event, got " + entries);
            }
            return entries;
        } finally {
            RECORDING.remove();
        }
    }

    private static void keyboard(Screen screen) {
        var key = new KeyEvent(65, 38, 0, false);
        var text = new CharacterEvent(0x1f980);
        if (!ScreenKeyboardEvents.allowKeyPress(screen).invoker().allowKeyPress(screen, key)) {
            throw new AssertionError("Key press vetoed");
        }
        ScreenKeyboardEvents.beforeKeyPress(screen).invoker().beforeKeyPress(screen, key);
        ScreenKeyboardEvents.afterKeyPress(screen).invoker().afterKeyPress(screen, key);
        if (!ScreenKeyboardEvents.allowCharType(screen).invoker().allowCharType(screen, text)) {
            throw new AssertionError("Code point vetoed");
        }
        ScreenKeyboardEvents.beforeCharType(screen).invoker().beforeCharType(screen, text);
        ScreenKeyboardEvents.afterCharType(screen).invoker().afterCharType(screen, text);
        if (!ScreenKeyboardEvents.allowKeyRelease(screen).invoker().allowKeyRelease(screen, key)) {
            throw new AssertionError("Key release vetoed");
        }
        ScreenKeyboardEvents.beforeKeyRelease(screen).invoker().beforeKeyRelease(screen, key);
        ScreenKeyboardEvents.afterKeyRelease(screen).invoker().afterKeyRelease(screen, key);
    }

    private static void mouse(Screen screen) {
        var button = new MouseButtonEvent(13.5, 8.25, new MouseButtonInfo(0, 0));
        if (!ScreenMouseEvents.allowMouseClick(screen).invoker().allowMouseClick(screen, button)) {
            throw new AssertionError("Click vetoed");
        }
        ScreenMouseEvents.beforeMouseClick(screen).invoker().beforeMouseClick(screen, button);
        if (ScreenMouseEvents.afterMouseClick(screen).invoker().afterMouseClick(screen, button, false)) {
            throw new AssertionError("Click consumed");
        }
        if (!ScreenMouseEvents.allowMouseDrag(screen).invoker().allowMouseDrag(screen, button, 0.5, -1)) {
            throw new AssertionError("Drag vetoed");
        }
        ScreenMouseEvents.beforeMouseDrag(screen).invoker().beforeMouseDrag(screen, button, 0.5, -1);
        if (ScreenMouseEvents.afterMouseDrag(screen).invoker().afterMouseDrag(screen, button, 0.5, -1, true)) {
            throw new AssertionError("Drag consumed");
        }
        if (!ScreenMouseEvents.allowMouseRelease(screen).invoker().allowMouseRelease(screen, button)) {
            throw new AssertionError("Release vetoed");
        }
        ScreenMouseEvents.beforeMouseRelease(screen).invoker().beforeMouseRelease(screen, button);
        if (ScreenMouseEvents.afterMouseRelease(screen).invoker().afterMouseRelease(screen, button, true)) {
            throw new AssertionError("Release consumed");
        }
        if (!ScreenMouseEvents.allowMouseScroll(screen).invoker().allowMouseScroll(screen, 3, 4, 5, 6)) {
            throw new AssertionError("Scroll vetoed");
        }
        ScreenMouseEvents.beforeMouseScroll(screen).invoker().beforeMouseScroll(screen, 3, 4, 5, 6);
        if (ScreenMouseEvents.afterMouseScroll(screen).invoker().afterMouseScroll(screen, 3, 4, 5, 6, false)) {
            throw new AssertionError("Scroll consumed");
        }
    }
}
