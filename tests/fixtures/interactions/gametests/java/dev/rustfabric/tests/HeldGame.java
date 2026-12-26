package dev.rustfabric.tests;

import com.mojang.authlib.GameProfile;
import dev.rustfabric.actions.Trace;
import io.netty.channel.embedded.EmbeddedChannel;
import java.util.UUID;
import net.fabricmc.fabric.api.event.player.UseItemCallback;
import net.minecraft.commands.ParseContext;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;

final class HeldGame {
    private static void command(ServerPlayer player, String mode) throws Exception {
        var level = player.level();
        var server = level.getServer();
        var source = server.createCommandSourceStack(level).withEntity(player);
        if (mode.equals("foreign")) {
            var other = server.getLevel(net.minecraft.world.level.Level.NETHER);
            if (other == null || other == level) throw new AssertionError("missing second dimension");
            source = source.withLevel(other);
        }
        var parsed = server.getCommands().parseBox().parse("/rf_items " + mode, ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        if (parsed.getCommand().run(parsed) != 1) throw new AssertionError("publication " + mode);
    }

    private static void use(ServerPlayer player, Item item, boolean tool, boolean wand) {
        var hand = InteractionHand.MAIN_HAND;
        player.setItemInHand(hand, new ItemStack(item));
        long before = Trace.hits(0);
        long previous = Trace.hits(65);
        var result = UseItemCallback.EVENT.invoker().interact(player, player.level(), hand);
        if (result != (wand ? InteractionResult.FAIL : InteractionResult.PASS)) {
            throw new AssertionError("held decision " + result);
        }
        for (int slot = 0; slot < 65; ++slot) {
            if (Trace.hits(slot) != before + (tool ? 1 : 0)) throw new AssertionError("tools " + slot);
        }
        if (Trace.hits(65) != previous + (wand ? 1 : 0)) throw new AssertionError("wands");
    }

    static void check(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var cookie = CommonListenerCookie.createInitial(new GameProfile(UUID.randomUUID(), "GateTest"), false);
        var player = new ServerPlayer(server, level, cookie.gameProfile(), cookie.clientInformation());
        var wire = new Connection(PacketFlow.SERVERBOUND);
        var channel = new EmbeddedChannel(wire);
        var players = server.getPlayerList();
        try {
            players.placeNewPlayer(wire, player, cookie);
            use(player, Items.DIRT, true, true);
            command(player, "publish");
            use(player, Items.DIRT, false, false);
            use(player, Items.WOODEN_AXE, true, false);
            use(player, Items.STICK, false, true);
            command(player, "no-tools");
            use(player, Items.WOODEN_AXE, false, false);
            command(player, "foreign");
            use(player, Items.DIRT, true, false);
            command(player, "publish");
            use(player, Items.DIRT, false, false);
            command(player, "override");
            use(player, Items.DIRT, true, false);
            command(player, "publish");
            command(player, "missing");
            use(player, Items.DIRT, true, false);
            command(player, "publish");
            command(player, "forget");
            use(player, Items.DIRT, true, false);
            command(player, "clear");
            use(player, Items.DIRT, true, true);
        } finally {
            players.remove(player);
            channel.finishAndReleaseAll();
        }
        test.succeed();
    }
}
