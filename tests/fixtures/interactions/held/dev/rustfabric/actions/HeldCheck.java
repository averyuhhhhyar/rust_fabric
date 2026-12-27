package dev.rustfabric.actions;

import net.fabricmc.fabric.api.event.player.UseItemCallback;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;

import static net.fabricmc.fabric.api.entity.event.v1.ServerEntityLevelChangeEvents.AFTER_PLAYER_CHANGE_LEVEL;
import static net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.END_DATA_PACK_RELOAD;
import static net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents.SERVER_STOPPED;
import static net.fabricmc.fabric.api.networking.v1.ServerPlayConnectionEvents.DISCONNECT;
import static net.minecraft.core.registries.BuiltInRegistries.AXE;
import static net.minecraft.core.registries.BuiltInRegistries.STICK;
import static net.minecraft.world.InteractionHand.MAIN_HAND;
import static net.minecraft.world.InteractionHand.OFF_HAND;
import static net.minecraft.world.InteractionResult.FAIL;
import static net.minecraft.world.InteractionResult.PASS;

public final class HeldCheck {
    private static int tools;
    private static int wands;
    private static int entries;
    private static int listeners = 65;
    static int scans;
    private static int scratches;

    static <T> T scratch(T value) {
        ++scratches;
        return value;
    }

    private static void check(boolean ok, String name) {
        if (!ok) throw new AssertionError(name);
    }

    private static void use(Player player, Level level, boolean tool, boolean wand) {
        var result = UseItemCallback.EVENT.handler().interact(player, level, MAIN_HAND);
        check(result == (wand ? FAIL : PASS), "wrong continuation");
        if (tool) ++tools;
        if (wand) ++wands;
        if (tool || wand) ++entries;
        check(Check.transitions.get() == entries, "unexpected native calls");
        for (int i = 0; i < listeners; ++i) check(Trace.hits(i) == tools, "wrong tools " + i);
        check(Trace.hits(65) == wands, "wrong wands");
    }

    private static void deny(MinecraftServer server, ServerPlayer actor, Level level) {
        check(NativeBridge.Held.publish(server, actor, level, 1, ""), "empty tools");
        check(NativeBridge.Held.publish(server, actor, level, 2, ""), "empty wands");
        int previous = actor.reads;
        use(actor, level, false, false);
        check(actor.reads == previous, "empty lists read the stack");
    }

    private static void uniform(String mode, MinecraftServer server, ServerPlayer player, Level level) {
        if (mode.equals("held-one")) listeners = 1;
        check(NativeBridge.Held.publish(server, player, level, 1, "demo:axe"), "publish axe");
        player.item = STICK;
        for (int i = 0; i < 256; ++i) use(player, level, false, false);
        check(scans == 256 && player.reads == 256 && scratches == 0, "uniform rejection");
        player.item = AXE;
        use(player, level, true, false);
        check(scans == 257 && player.reads == 257 && scratches == 0, "uniform acceptance");
        if (mode.equals("held-late")) {
            // Only the tail distinguishes the new unfiltered slot from the gated listeners.
            player.item = STICK;
            use(player, level, false, true);
            check(scratches == 1, "mixed mask after refresh");
            player.item = AXE;
            use(player, level, true, true);
            return;
        }
        check(NativeBridge.Held.publish(server, player, level, 1, ""), "empty list");
        use(player, level, false, false);
        check(scans == 258 && player.reads == 257, "empty list read");
        check(NativeBridge.Held.publish(server, player, level, 1, "demo:axe"), "restore axe");
        player.item = STICK;
        player.onRead = () -> {
            check(NativeBridge.Held.publish(server, player, level, 1, "demo:stick"), "rebind");
            use(player, level, true, false);
        };
        use(player, level, true, false);
        player.item = AXE;
        player.onRead = () -> player.connection = new Object();
        use(player, level, true, false);
        check(NativeBridge.Held.publish(server, player, level, 1, "demo:stick"), "new owner");
        player.onRead = () -> DISCONNECT.handler().disconnect(player.connection, server);
        use(player, level, true, false);
        check(scratches == 0, "unexpected mixed mask");
    }

    private static void publishing(MinecraftServer server, MinecraftServer second,
                                   ServerPlayer player, Level level) {
        var sibling = new ServerPlayer();
        sibling.world = level;
        player.item = STICK;
        deny(server, player, level);
        player.onLevel = () -> {
            use(player, level, true, false);
            check(NativeBridge.Held.publish(server, player, level, 1, "demo:stick"), "inner rebind");
        };
        check(!NativeBridge.Held.publish(server, player, level, 1, "demo:axe"), "stale rebind");
        use(player, level, true, false);

        BuiltInRegistries.onResolve = () -> NativeBridge.Held.forget(server, null, 1);
        check(!NativeBridge.Held.publish(server, player, level, 1, "demo:axe"), "stale clear");
        use(player, level, true, false);

        BuiltInRegistries.onResolve = () -> {
            var other = new Level(false);
            player.world = other;
            AFTER_PLAYER_CHANGE_LEVEL.handler().change(player, level, other);
            player.world = level;
            AFTER_PLAYER_CHANGE_LEVEL.handler().change(player, other, level);
        };
        check(!NativeBridge.Held.publish(server, player, level, 1, "demo:axe"), "stale return");
        use(player, level, true, true);

        BuiltInRegistries.onResolve = () -> END_DATA_PACK_RELOAD.handler().end(server, null, true);
        check(!NativeBridge.Held.publish(server, player, level, 1, "demo:axe"), "stale reload");
        use(player, level, true, true);

        BuiltInRegistries.onResolve = () -> {
            deny(server, sibling, level);
            NativeBridge.Held.forget(server, player, 2);
            END_DATA_PACK_RELOAD.handler().end(second, null, true);
        };
        check(NativeBridge.Held.publish(server, player, level, 1, "demo:axe"), "unrelated changes");
        use(player, level, false, true);
        use(sibling, level, false, false);
    }

    public static void main(String[] args) throws Exception {
        new ActionsMain().onInitialize();
        var server = new MinecraftServer();
        var second = new MinecraftServer();
        var level = new Level(false);
        var other = new Level(false);
        var player = new ServerPlayer();
        var peer = new ServerPlayer();
        player.world = level;
        peer.world = other;
        if (!args[0].equals("held")) {
            uniform(args[0], server, player, level);
            System.out.println(args[0] + " passed with " + entries + " native entries and " + scans + " rule scans");
            return;
        }
        use(player, level, true, true);
        check(player.reads == 0, "unpublished access");
        check(!NativeBridge.Held.publish(server, player, level, 3, "demo:stick"), "unselected slot");
        check(NativeBridge.Held.publish(server, player, level, 1, "demo:axe"), "publish axe");
        check(NativeBridge.Held.publish(server, player, level, 2, "demo:stick"), "publish stick");
        player.item = AXE;
        use(player, level, true, false);
        player.item = STICK;
        use(player, level, false, true);
        player.item = null;
        for (int i = 0; i < 256; ++i) use(player, level, false, false);
        check(player.reads == 258 && BuiltInRegistries.resolutions == 2, "duplicate reads");
        var handler = UseItemCallback.EVENT.handler();
        check(handler.interact(player, level, OFF_HAND) == PASS, "off hand");
        check(handler.interact(player, new Level(true), MAIN_HAND) == PASS, "client");
        check(player.reads == 258, "irrelevant route read");
        // The nested call uses the same mask scratch on this thread. Its
        // first and overflow bits must never determine the outer decision.
        player.item = AXE;
        player.onRead = () -> {
            player.item = STICK;
            use(player, level, false, true);
            player.item = AXE;
        };
        use(player, level, true, false);
        check(player.reads == 260, "reentrant stack read count");
        use(peer, level, true, true);
        use(player, other, true, true);
        check(NativeBridge.Held.publish(server, player, level, 2,
            "demo:stick\ndemo:axe\ndemo:stick"), "multiple items");
        player.item = AXE;
        use(player, level, true, true);
        check(!NativeBridge.Held.publish(server, player, level, 2, "demo:missing"), "missing key");
        player.item = null;
        use(player, level, false, true);
        deny(second, peer, other);
        deny(server, player, level);
        var previous = player.connection;
        var close = Thread.ofPlatform().start(() -> DISCONNECT.handler().disconnect(previous, server));
        close.join();
        use(player, level, true, true);
        check(!NativeBridge.Held.publish(server, player, level, 1, "demo:axe"), "stale publication");
        player.connection = new Object();
        deny(server, player, level);
        DISCONNECT.handler().disconnect(previous, server);
        use(player, level, false, false);
        // A redirected command invalidates only its player's requested slot.
        check(!NativeBridge.Held.publish(server, player, other, 1, ""), "foreign command");
        use(player, level, true, false);
        use(peer, other, false, false);
        player.world = other;
        AFTER_PLAYER_CHANGE_LEVEL.handler().change(player, level, other);
        use(player, other, true, true);
        deny(server, player, other);
        player.world = level;
        AFTER_PLAYER_CHANGE_LEVEL.handler().change(player, other, level);
        use(player, level, true, true);
        deny(server, player, level);
        check(NativeBridge.Held.publish(server, player, level, 1, "demo:axe"), "reload probe");
        player.onRead = () -> END_DATA_PACK_RELOAD.handler().end(server, null, true);
        use(player, level, true, true);
        deny(server, player, level);
        publishing(server, second, player, level);
        deny(second, peer, other);
        BuiltInRegistries.onResolve = () -> SERVER_STOPPED.handler().stopped(server);
        check(!NativeBridge.Held.publish(server, player, level, 1, "demo:axe"), "stale stop");
        ++entries;
        check(Trace.hits(66) == 1, "stop observer");
        use(player, level, true, true);
        use(peer, other, false, false);
        System.out.println("Held filters passed with " + entries + " native entries");
    }
}
