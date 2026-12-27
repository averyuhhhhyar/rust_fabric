package dev.rustfabric.tests;

import dev.tests.ScreenProbe;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.CharacterEvent;
import net.minecraft.network.chat.Component;

final class ScreenChecks {
    private ScreenChecks() {}

    static void run(Minecraft client) {
        if (!client.isSameThread()) throw new AssertionError("screen probe owner");
        var screen = new Screen(Component.literal("event lifecycle")) {};
        ScreenProbe.trace(true);
        try {
            screen.init(320, 240);
            exercise(screen, false);
            expect(1245, ScreenProbe.trace(true));
            screen.resize(321, 241);
            exercise(screen, true);
            expect(12457, ScreenProbe.trace(true));
            screen.resize(322, 242);
            exercise(screen, false);
            expect(12457, ScreenProbe.trace(false));
        } finally {
            ScreenProbe.trace(false);
        }
    }

    private static void exercise(Screen screen, boolean initial) {
        var keyboard = ScreenKeyboardEvents.allowCharType(screen).invoker();
        if (keyboard.allowCharType(screen, new CharacterEvent(0x1f980))) {
            throw new AssertionError("screen allow callback ignored veto");
        }
        var mouse = ScreenMouseEvents.afterMouseScroll(screen).invoker();
        // The aggregate return reflects this event's votes, even when
        // Minecraft itself already consumed the scroll.
        if (mouse.afterMouseScroll(screen, -0.0, Math.nextDown(1.0),
                Double.MIN_VALUE, 42.125, initial) == initial) {
            throw new AssertionError("screen consumption was not forwarded");
        }
        ScreenEvents.beforeTick(screen).invoker().beforeTick(screen);
    }

    private static void expect(int expected, int actual) {
        if (expected != actual) throw new AssertionError("screen callbacks " + actual + " expected " + expected);
    }
}
