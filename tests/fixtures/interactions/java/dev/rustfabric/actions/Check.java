package dev.rustfabric.actions;

import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;
import net.fabricmc.fabric.api.event.player.AttackBlockCallback;
import net.fabricmc.fabric.api.event.player.UseBlockCallback;
import net.fabricmc.fabric.api.event.player.UseItemCallback;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.phys.BlockHitResult;

import static net.minecraft.world.InteractionHand.*;
import static net.minecraft.world.InteractionResult.*;

public final class Check {
    // Test-only source instrumentation. Counts dispatch calls, including
    // nested invocations, independently from the Rust callback counters.
    static final AtomicLong transitions = new AtomicLong();

    private static void check(boolean pass, String message) {
        if (!pass) throw new AssertionError(message);
    }

    private static void hit(int slot, long expected) {
        long actual = Trace.hits(slot);
        check(actual == expected, "listener " + slot + " got " + actual + " expected " + expected);
    }

    private static void use(Level world, InteractionHand hand, InteractionResult expected) {
        var actual = UseItemCallback.EVENT.handler().interact(new Player(), world, hand);
        check(actual == expected, "expected " + expected + " got " + actual);
    }

    private static void singleAndMixed() {
        var player = new Player();
        var pos = new BlockPos();
        var hit = new BlockHitResult();
        var attack = AttackBlockCallback.EVENT.handler();
        var block = UseBlockCallback.EVENT.handler();
        for (boolean client : new boolean[]{true, false}) {
            var world = new Level(client);
            for (var hand : InteractionHand.values()) {
                var actual = attack.interact(player, world, hand, pos, Direction.UP);
                check(actual == (!client && hand == MAIN_HAND ? FAIL : PASS), "attack mismatch");
                check(block.interact(player, world, hand, hit) == CONSUME, "mixed mismatch");
            }
            check(world.reads == 2, "hand-only filter should not read the level");
        }
        hit(134, 1);
        hit(135, 2);
        hit(136, 4);
        check(transitions.get() == 5, "one attack and four mixed dispatches");
    }

    private static void growth() {
        var client = new Level(true);
        var server = new Level(false);
        for (int n = 0; n < 1024; ++n) {
            use(client, MAIN_HAND, PASS);
            use(client, OFF_HAND, PASS);
        }
        check(transitions.get() == 5, "rejected actions reached Rust");
        use(server, OFF_HAND, SUCCESS_SERVER);
        // The initial client/off-hand invocation has no applicable listener.
        // Its side accessor reenters the server and installs 132 new callbacks.
        // They cannot join the already-started invocation or the nested one.
        client.onRead = () -> use(server, MAIN_HAND, PASS);
        use(client, OFF_HAND, PASS);
        check(transitions.get() == 7, "a late registration ran in a suspended invocation");
        hit(0, 1);
        hit(1, 1);
        hit(2, 1);
        hit(3, 0);
        for (int i = 4; i < 134; ++i) hit(i, 0);
    }

    private static void concurrent() throws InterruptedException {
        var error = new AtomicReference<Throwable>();
        var workers = new Thread[4];
        for (int w = 0; w < workers.length; ++w) {
            workers[w] = Thread.ofPlatform().start(() -> {
                try {
                    for (int i = 0; i < 128; ++i) {
                        var server = new Level(false);
                        var client = new Level(true);
                        use(server, MAIN_HAND, FAIL);
                        use(server, OFF_HAND, SUCCESS_SERVER);
                        use(client, MAIN_HAND, PASS);
                        use(client, OFF_HAND, PASS);
                        check(server.reads == 2 && client.reads == 2, "repeated side checks");
                    }
                } catch (Throwable failure) {
                    error.compareAndSet(null, failure);
                }
            });
        }
        for (var worker : workers) worker.join();
        if (error.get() != null) throw new AssertionError(error.get());
        long rounds = workers.length * 128L;
        check(transitions.get() == 7 + 3 * rounds, "dispatch count after refresh");
        for (int i = 0; i < 3; ++i) hit(i, 1 + rounds);
        for (int i = 3; i < 134; ++i) hit(i, rounds);
    }

    public static void main(String[] args) throws Exception {
        var mod = new ActionsMain();
        mod.onInitialize();
        mod.onInitialize();
        singleAndMixed();
        growth();
        concurrent();
        System.out.println("Interaction checks passed with " + transitions + " native entries");
    }
}
