package dev.rustfabric.tests;

import dev.rustfabric.callbacks.Caller;
import dev.rustfabric.callbacks.Failure;
import dev.rustfabric.callbacks.Handled;
import dev.rustfabric.callbacks.Notice;
import dev.rustfabric.callbacks.Observer;
import dev.rustfabric.callbacks.Ordered;
import dev.rustfabric.callbacks.Scale;
import java.util.concurrent.atomic.AtomicInteger;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;

public final class CustomEventTest {
    @GameTest
    public void publishedCallbacks(GameTestHelper test) {
        var calls = new AtomicInteger();
        Notice.EVENT.register(delta -> calls.addAndGet(delta));
        test.assertTrue(Caller.forward(5) == 5 && calls.get() == 5,
            "Rust invokes the Java event and reaches both listeners once");
        Scale.EVENT.register((factor, value) -> value + 2);
        test.assertTrue(Scale.fire(4, 3) == 14 && Scale.EVENT.invoker().scale(2, 4) == 10,
            "Chaining uses the parameter with the result type");

        var first = new IllegalArgumentException("first");
        var second = new IllegalStateException("second");
        Failure.EVENT.register(() -> { throw first; });
        Failure.EVENT.register(() -> { throw second; });
        try {
            Failure.fire();
            throw new AssertionError("Missing callback failure");
        } catch (IllegalArgumentException err) {
            test.assertTrue(err == first && err.getSuppressed().length == 1
                && err.getSuppressed()[0] == second, "Fabric exception policy");
        }

        var observed = new AtomicInteger();
        Observer.EVENT.register(value -> observed.incrementAndGet() > 0);
        test.assertTrue(!Observer.fire(-1) && observed.get() == 1, "ALL_TRUE has no early exit");
        test.assertTrue(Handled.fire(7) && !Handled.fire(5), "Sole Panama listener");
        Handled.EVENT.register(value -> observed.incrementAndGet() > 0);
        test.assertTrue(Handled.fire(7) && observed.get() == 1, "STOP_ON_TRUE skips later callbacks");
        test.assertTrue(Handled.fire(5) && observed.get() == 2, "Fallback runs exactly once");

        Ordered.EVENT.register(Identifier.parse("probe:last"), value -> value * 10 + 3);
        Ordered.EVENT.register(value -> value * 10 + 2);
        test.assertTrue(Ordered.fire(0) == 123, "Declared phase order overrides registration order");
        test.succeed();
    }
}
