package dev.rustfabric.tests;

import com.mojang.serialization.Codec;
import java.util.Objects;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CyclicBarrier;
import java.util.concurrent.TimeUnit;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.fabricmc.fabric.api.permission.v1.PermissionContext;
import net.fabricmc.fabric.api.permission.v1.PermissionNode;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.permissions.PermissionLevel;
import net.minecraft.server.players.NameAndId;

public final class PermissionTest {
    private static final UUID PLAYER = UUID.fromString("edcba987-6543-210f-8abc-def012345678");
    private static final UUID OTHER = UUID.fromString("edcba987-6543-210f-8abc-def012345679");
    private static final String NAME = "Joueur🧩";

    private static void expect(Object wanted, Object value) {
        if (!Objects.equals(wanted, value)) {
            throw new AssertionError("Expected " + wanted + ", got " + value);
        }
    }

    private static PermissionContext context(UUID id) {
        return PermissionContext.create(id, PermissionContext.Type.PLAYER, PermissionLevel.GAMEMASTERS)
                .set(PermissionContext.NAME, NAME);
    }

    private static void requests() {
        var owner = context(PLAYER);
        expect(true, owner.checkPermission(PermissionNode.of("rf", "allow"), false));
        expect(false, owner.checkPermission(PermissionNode.of("rf", "deny"), true));
        expect(0, owner.checkPermission(PermissionNode.ofInteger("rf", "limit"), 42));
        expect(Integer.MIN_VALUE, owner.checkPermission(PermissionNode.ofInteger("rf", "next")));
        expect(null, owner.checkPermission(PermissionNode.ofString("rf", "allow")));
        expect(null, owner.checkPermission(PermissionNode.of("rf", "absent")));
        expect(null, context(OTHER).checkPermission(PermissionNode.of("rf", "allow")));
        expect(NAME + "\0原", owner.checkPermission(PermissionNode.ofString("rf", "label")));

        // Node validation issues another request before returning the outer value.
        Codec<String> custom = Codec.STRING.xmap(value -> value, value -> value);
        boolean[] checked = {false};
        var node = PermissionNode.ofCustom("rf", "validated", custom, value -> {
            expect(0, owner.checkPermission(PermissionNode.ofInteger("rf", "limit")));
            checked[0] = true;
            return "checked".equals(value);
        });
        expect("checked", owner.checkPermission(node));
        expect(true, checked[0]);
        try {
            owner.checkPermission(PermissionNode.ofCustom("rf", "validated", custom, value -> false));
            throw new AssertionError("Expected custom node rejection");
        } catch (IllegalArgumentException expected) {
            expect(true, owner.checkPermission(PermissionNode.of("rf", "allow")));
        }
    }

    // Each worker owns its context. No game state is captured or read off-thread.
    private static CompletableFuture<Void> worker(CyclicBarrier barrier) {
        return CompletableFuture.runAsync(() -> {
            try {
                barrier.await(5, TimeUnit.SECONDS);
            } catch (Exception e) {
                throw new AssertionError(e);
            }
            for (int i = 0; i < 64; i++) requests();
        }, task -> Thread.ofPlatform().daemon().start(task));
    }

    private static void poll(GameTestHelper test, CompletableFuture<Void> done) {
        if (!done.isDone()) {
            test.runAfterDelay(1, () -> poll(test, done));
            return;
        }
        done.join();
        test.succeed();
    }

    @GameTest(maxTicks = 10000)
    public void permissionNodes(GameTestHelper test) {
        requests();
        var server = test.getLevel().getServer();
        var unnamed = PermissionContext.offlinePlayer(PLAYER, server);
        var named = PermissionContext.offlinePlayer(new NameAndId(PLAYER, "prior"), server);
        var unknown = PermissionContext.offlinePlayer(OTHER, server);
        expect(NAME, unnamed.resultNow().get(PermissionContext.NAME));
        expect("first", named.resultNow().get(PermissionContext.NAME));
        expect(null, unknown.resultNow().get(PermissionContext.NAME));
        var barrier = new CyclicBarrier(2);
        poll(test, CompletableFuture.allOf(worker(barrier), worker(barrier)));
    }
}
