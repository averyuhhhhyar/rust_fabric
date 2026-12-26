package dev.rustfabric.tests;

import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.util.Mth;

public final class HookTest {
    @GameTest
    public void nativeHooks(GameTestHelper context) {
        try {
            Class<?> api = Class.forName("dev.example.Calculator");
            if (!api.getMethod("sum", int.class, int.class).invoke(null, 2, 5).equals(7)
                || !api.getMethod("sum", long.class, long.class).invoke(null, 10L, 20L).equals(30L)
                || !api.getMethod("echo", String.class).invoke(null, "🙂").equals("Rust 🙂")
                || !api.getMethod("label", String.class, int.class, String.class)
                    .invoke(null, "値", -41, "🙂").equals("値-41🙂")
                || !api.getMethod("roundTrip", int.class).invoke(null, -41).equals(41)) {
                throw new AssertionError("Java and Rust disagree");
            }
            if (Mth.square(123) != 12345 || Mth.square(13) != 169) throw new AssertionError("mixin");
            System.out.println("rf_hooks:passed");
            context.succeed();
        } catch (ReflectiveOperationException e) {
            throw new AssertionError(e);
        }
    }
}
