// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.mojang.authlib.GameProfile;
import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.NotABlockException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.blocks.BaseItem;
import com.sk89q.worldedit.command.tool.NavigationWand;
import com.sk89q.worldedit.command.tool.SelectionWand;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.coremc.internal.ThreadSafeCache;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.extent.inventory.OutOfBlocksException;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.fabric.internal.FabricWorldEdit;
import com.sk89q.worldedit.internal.cui.SelectionMinMaxEvent;
import com.sk89q.worldedit.internal.cui.SelectionPointEvent;
import com.sk89q.worldedit.internal.cui.SelectionShapeEvent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.ExtendingCuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.ExtendingPolygonal2DRegionSelector;
import com.sk89q.worldedit.regions.selector.Polygonal2DRegionSelector;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.gamemode.GameModes;
import com.sk89q.worldedit.world.item.ItemTypes;
import com.sk89q.worldedit.world.weather.WeatherType;
import com.sk89q.worldedit.world.weather.WeatherTypes;
import io.netty.buffer.Unpooled;
import io.netty.channel.embedded.EmbeddedChannel;
import io.netty.util.ReferenceCountUtil;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.UUID;
import java.util.function.Consumer;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.core.component.DataComponents;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.network.Connection;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.common.ClientboundCustomPayloadPacket;
import net.minecraft.network.protocol.common.ServerboundCustomPayloadPacket;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.server.permissions.LevelBasedPermissionSet;
import net.minecraft.world.Container;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.block.Blocks;

/** Run against the actual mod and a logged-in server player. No external client is needed. */
public final class PlayerTest {
    @GameTest
    public void liveActor(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var manager = WorldEdit.getInstance().getPlatformManager();
        test.assertTrue(manager.getPreferred(Capability.WORLD_EDITING).valueOrThrow() == FabricWorldEdit.getPlatform(),
            "Fabric editing provider lost");
        test.assertTrue(!manager.getExecutorService().isShutdown(), "Platform not ready");
        var players = server.getPlayerList();
        var profile = new GameProfile(UUID.randomUUID(), "RFActor");
        var cookie = CommonListenerCookie.createInitial(profile, false);
        var player = new ServerPlayer(server, level, profile, cookie.clientInformation());
        var wire = new Connection(PacketFlow.SERVERBOUND);
        var channel = new EmbeddedChannel(wire);
        try {
            players.op(player.nameAndId(), Optional.of(LevelBasedPermissionSet.OWNER), Optional.empty());
            players.placeNewPlayer(wire, player, cookie);
            var cache = ThreadSafeCache.getInstance();
            cache.clear();
            test.assertTrue(FabricWorldEdit.tickDue(server), "Refresh due after clearing online IDs");
            FabricWorldEdit.tick(server);
            test.assertTrue(cache.getOnlineIds().contains(player.getUUID()), "Owner refresh missed player");
            test.assertTrue(!FabricWorldEdit.tickDue(server), "Idle maintenance deadline");
            var adapter = FabricAdapter.get();
            var source = server.createCommandSourceStack(level);
            var console = adapter.adaptCommandSource(source);
            test.assertTrue(!console.isPlayer() && console.getSessionKey().isActive(), "Console key");
            var actor = (CoreMcPlayer) adapter.adaptCommandSource(source.withEntity(player));
            var sessions = WorldEdit.getInstance().getSessionManager();
            try {
                var key = actor.getSessionKey();
                test.assertTrue(actor.getPlayer() == player && key.getUniqueId().equals(player.getUUID()), "Player ID");
                test.assertTrue(key.isPersistent() && key.isActive() && key.getName().equals("RFActor"), "Session key");
                var second = adapter.fromNativePlayer(player);
                test.assertTrue(sessions.get(actor) == sessions.get(second), "Duplicate wrapper session");
                test.assertTrue(actor.canDestroyBedrock(), "Operator command permission");
                actor.checkPermission("worldedit.override.bedrock");
                actor.printInfo(TextComponent.of("Actor: ☃"));
                player.setYRot(22.5f);
                player.setXRot(67.5f);
                test.assertTrue(actor.getCardinalDirection() == Direction.SOUTHWEST, "Yaw boundary");
                player.setXRot(Math.nextUp(67.5f));
                test.assertTrue(actor.getCardinalDirection(180) == Direction.DOWN, "Pitch before offset");
                selectionEvents(actor, player, channel);
                hands(test, actor, player);
                toolInput(test, actor, player);
                ToolInputLive.run(test, actor, player);
                world(test, actor);
                dev.rustfabric.worldedit.EntityInsertTest.run(test, actor.getWorld());
                EntityFilterLive.run(test, player);
                sessionSelection(test, actor, player);
                polygonSelection(test, actor, player);
                BrushHistoryLive.run(test, actor, player);
                if (Boolean.getBoolean("rustfabric.worldedit.snapshotChoice")) {
                    SnapshotChoiceLive.run(test, actor, player);
                }
                HistoryRejoin.run(test, player);
                ClipboardLive.run(test, actor, player);
            } finally {
                sessions.remove(actor);
            }
        } finally {
            try {
                if (players.getPlayer(player.getUUID()) == player) players.remove(player);
                players.deop(player.nameAndId());
            } finally {
                channel.finishAndReleaseAll();
            }
        }
        System.out.println("RF_ACTOR live player, permissions, registry, session and tile data OK");
        test.succeed();
    }

    private static void polygonSelection(GameTestHelper test, CoreMcPlayer actor, ServerPlayer player)
            throws Exception {
        var view = WorldEdit.getInstance().getSessionManager().get(actor);
        var source = player.createCommandSourceStack();
        Consumer<String> run = text -> source.getServer().getCommands().performPrefixedCommand(source, text);
        var world = actor.getWorld();
        run.accept("//sel");
        run.accept("//sel poly");
        run.accept("//pos1 -4,160,-4");
        var selector = view.getRegionSelector(world);
        test.assertTrue(selector instanceof Polygonal2DRegionSelector && !selector.isDefined(), "Partial polygon");
        run.accept("//pos2 4,158,-4");
        run.accept("//pos2 4,161,4");
        run.accept("//pos2 -4,159,4");
        test.assertTrue(view.getRegionSelector(world) == selector
            && selector.getPrimaryPosition().equals(BlockVector3.at(-4, 160, -4))
            && view.getSelection(world).getVolume() == 324, "Ordered polygon and inclusive range");
        run.accept("//sel polyextend");
        run.accept("//pos2 0,162,0");
        var extended = view.getRegionSelector(world);
        test.assertTrue(extended instanceof ExtendingPolygonal2DRegionSelector polygon
            && polygon.getPointCount() == 5 && polygon.getRegion().getPoints().getFirst().x() == 0,
            "Tied insertion changed vertex order");
        run.accept("//sel");
        run.accept("//sel extend");
        run.accept("//pos1 4,159,4");
        run.accept("//pos2 3,160,3");
        test.assertTrue(view.getRegionSelector(world) instanceof ExtendingCuboidRegionSelector
            && view.getSelection(world).getVolume() == 8, "Extending cuboid");
        System.out.println("RF_POLYGON ordered command vertices and extending selectors OK");
        RoundLive.run(test, actor, view, run);
        ConvexLive.run(test, actor, view, run);
        DefaultLive.run(test, actor, view, run);
    }

    private static void sessionSelection(GameTestHelper test, CoreMcPlayer actor, ServerPlayer player)
            throws Exception {
        var sessions = WorldEdit.getInstance().getSessionManager();
        var view = sessions.get(actor);
        var world = actor.getWorld();
        var source = player.createCommandSourceStack();
        Consumer<String> run = text -> source.getServer().getCommands().performPrefixedCommand(source, text);
        view.setUseServerCUI(true);
        run.accept("//drawsel");
        test.assertTrue(!view.shouldUseServerCUI(), "API display preference did not reach command");
        run.accept("//drawsel");
        test.assertTrue(view.shouldUseServerCUI(), "Command display preference did not reach API");
        run.accept("//drawsel off");
        test.assertTrue(!view.shouldUseServerCUI(), "Explicit display disable");
        // Metadata only. This fixture never invokes a script command.
        view.setLastScript("synthetic/雪");
        try {
            view.setLastScript("\ud800");
            throw new AssertionError("Lost malformed script name");
        } catch (IllegalArgumentException expected) {
            test.assertTrue("synthetic/雪".equals(view.getLastScript()), "Failed write changed the saved name");
        }
        view.setLastScript(null);
        test.assertTrue(view.getLastScript() == null, "Explicit name reset");
        System.out.println("RF_PROFILE display command and metadata OK");
        CommandEventsLive.observe(test, player, run, "//pos1 32,160,32", true);
        var selector = view.getRegionSelector(world);
        test.assertTrue(!view.isSelectionDefined(world) && selector.getPrimaryPosition().equals(BlockVector3.at(32, 160, 32)),
            "Partial command selection");
        CommandEventsLive.observe(test, player, run, "//pos2 30,159,31", false);
        System.out.println("RF_COMMAND_EVENT authority, route snapshot, actor and cancellation OK");
        test.assertTrue(view.isSelectionDefined(world) && view.getSelectionWorld().equals(world), "Selection ownership");
        test.assertTrue(view.getSelection().getVolume() == 12 && view.getSelection(world) == selector.getRegion(),
            "Retained command selector");
        run.accept("//sel");
        try {
            view.getSelection();
            throw new AssertionError("Stale command selection");
        } catch (IncompleteRegionException expected) {
            test.assertTrue(!selector.isDefined(), "Retained selector did not clear");
        }
        var local = new CuboidRegionSelector(world, BlockVector3.ZERO, BlockVector3.ONE);
        view.setRegionSelector(world, local);
        test.assertTrue(view.getRegionSelector(world) == local, "Repeated read replaced Java selection");
        sessions.remove(actor);
        run.accept("//pos1 12,160,-3");
        test.assertTrue(view.getRegionSelector(world) == local && local.isDefined(), "Removed session followed commands");
        var platforms = WorldEdit.getInstance().getPlatformManager();
        Player proxy = platforms.createProxyActor((Player) actor);
        Player nested = platforms.createProxyActor(proxy);
        var replacement = sessions.get(nested);
        test.assertTrue(replacement == sessions.get(actor) && replacement == sessions.get(proxy),
            "Nested proxy lost the original player session");
        test.assertTrue(replacement != view && replacement.getRegionSelector(world).getPrimaryPosition()
            .equals(BlockVector3.at(12, 160, -3)), "Replacement did not read current selection");
        sessions.remove(nested);
        var failure = new IllegalStateException("location");
        class Reentrant extends CoreMcPlayer {
            boolean fail = true;
            LocalSession installed;

            Reentrant(ServerPlayer live) { super(FabricWorldEdit.getPlatform(), live); }

            @Override public Location getLocation() {
                if (fail) throw failure;
                installed = sessions.get(actor);
                return super.getLocation();
            }
        }
        var delegate = new Reentrant(player);
        Player wrapped = platforms.createProxyActor((Player) delegate);
        try {
            sessions.get(wrapped);
            throw new AssertionError("Missing location exception");
        } catch (IllegalStateException expected) {
            test.assertTrue(expected == failure && !sessions.contains(actor), "Failed session published");
        }
        delegate.fail = false;
        var winner = sessions.get(wrapped);
        test.assertTrue(winner == delegate.installed && winner == sessions.get(actor),
            "Reentrant player session was replaced");
        run.accept("//sel");
        MovementLive.run(test, actor);
    }

    private static final Identifier CUI = Identifier.parse("worldedit:cui");

    private static void selectionEvents(CoreMcPlayer actor, ServerPlayer player, EmbeddedChannel channel) {
        actor.dispatchCUIEvent(new SelectionShapeEvent("cuboid"));
        handshake(player, "v|bad");
        actor.dispatchCUIEvent(new SelectionMinMaxEvent(1, 2));
        expectSelection(player, channel, List.of());

        handshake(player, "v|0");
        expectSelection(player, channel, List.of("s|cuboid"));
        actor.dispatchCUIEvent(new SelectionShapeEvent("cylinder"));
        actor.dispatchCUIEvent(new SelectionShapeEvent("cuboid|p"));
        actor.dispatchCUIEvent(new SelectionShapeEvent("polyhedron"));
        actor.dispatchCUIEvent(new SelectionShapeEvent("cuboid"));
        actor.dispatchCUIEvent(new SelectionPointEvent(0, BlockVector3.at(-32, 0, 1), Long.MAX_VALUE));
        expectSelection(player, channel, List.of("s|cuboid", "p|0|-32|0|1|9223372036854775807"));
    }

    private static void handshake(ServerPlayer player, String packet) {
        var buffer = new RegistryFriendlyByteBuf(Unpooled.buffer(64, 64), player.registryAccess());
        try {
            buffer.writeIdentifier(CUI);
            buffer.writeBytes(packet.getBytes(StandardCharsets.UTF_8));
            var input = ServerboundCustomPayloadPacket.STREAM_CODEC.decode(buffer);
            if (buffer.isReadable() || !input.payload().type().id().equals(CUI)) throw new AssertionError("CUI codec");
            input.handle(player.connection);
        } finally {
            buffer.release();
        }
    }

    private static void expectSelection(ServerPlayer player, EmbeddedChannel channel, List<String> expected) {
        channel.runPendingTasks();
        channel.flush();
        var received = new ArrayList<String>();
        Object packet;
        while ((packet = channel.readOutbound()) != null) {
            try {
                if (!(packet instanceof ClientboundCustomPayloadPacket payload)
                    || !payload.payload().type().id().equals(CUI)) continue;
                var output = new RegistryFriendlyByteBuf(Unpooled.buffer(128, 1100), player.registryAccess());
                try {
                    ClientboundCustomPayloadPacket.GAMEPLAY_STREAM_CODEC.encode(output, payload);
                    if (!output.readIdentifier().equals(CUI)) throw new AssertionError("Wrong CUI route");
                    received.add(output.toString(StandardCharsets.UTF_8));
                } finally {
                    output.release();
                }
            } finally {
                ReferenceCountUtil.release(packet);
            }
        }
        if (!received.equals(expected)) throw new AssertionError("CUI messages " + received + ", expected " + expected);
    }

    private static void toolInput(GameTestHelper test, CoreMcPlayer actor, ServerPlayer player) throws Exception {
        var api = WorldEdit.getInstance();
        var session = api.getSessionManager().get(actor);
        var held = player.getMainHandItem();
        var item = ItemTypes.STICK;
        var previous = session.getTool(item);
        try {
            test.assertTrue(session.getTool(ItemTypes.WOODEN_AXE) instanceof SelectionWand
                && session.getTool(ItemTypes.COMPASS) instanceof NavigationWand, "Default tools");
            player.setItemInHand(InteractionHand.MAIN_HAND, new ItemStack(Items.STICK));
            GardenLive.run(test, actor, player, session);
            PickaxeLive.run(test, actor, player, session);
            session.setTool(item, new SelectionWand());
            var world = actor.getWorld();
            test.assertTrue(api.handleBlockLeftClick(actor, new Location(world, 2, 160, -3), Direction.NORTH)
                && api.handleBlockRightClick(actor, new Location(world, 3, 161, -2), Direction.UP),
                "Selection wand input ignored");
            test.assertTrue(session.getSelection(world).getVolume() == 8, "Bound tool lost its actor selection");
            session.setTool(item, null);
            test.assertTrue(!api.handleBlockLeftClick(actor, new Location(world, 6, 160, -3), Direction.WEST),
                "Removed tool still active");
        } finally {
            player.setItemInHand(InteractionHand.MAIN_HAND, held);
            session.setTool(ItemTypes.WOODEN_AXE, new SelectionWand());
            session.setTool(item, previous);
            session.getRegionSelector(actor.getWorld()).clear();
        }
    }

    private static void hands(GameTestHelper test, CoreMcPlayer actor, ServerPlayer player) throws Exception {
        player.setItemInHand(InteractionHand.MAIN_HAND, new ItemStack(Items.OAK_LOG, 3));
        var tool = new ItemStack(Items.STICK, 7);
        tool.set(DataComponents.CUSTOM_NAME, Component.literal("branch"));
        player.setItemInHand(InteractionHand.OFF_HAND, tool);
        var item = actor.getItemInHand(HandSide.OFF_HAND);
        test.assertTrue(item.getAmount() == 7 && item.getType().id().equals("minecraft:stick"), "Off-hand stack");
        test.assertTrue(actor.getBlockInHand(HandSide.MAIN_HAND).getBlockType().id().equals("minecraft:oak_log"),
            "Main-hand block");
        try {
            actor.getBlockInHand(HandSide.OFF_HAND);
            throw new AssertionError("Stick accepted as a block");
        } catch (NotABlockException expected) {
            test.assertTrue(expected.getRichMessage() != null, "Missing held-item error");
        }
        tool.set(DataComponents.CUSTOM_NAME, Component.literal("new"));
        tool.setCount(2);
        var copy = FabricAdapter.get().toNativeItemStack(item);
        test.assertTrue(copy.getCount() == 7 && copy.get(DataComponents.CUSTOM_NAME).getString().equals("branch"),
            "Deferred component conversion observed a later mutation");
    }

    private static void world(GameTestHelper test, CoreMcPlayer actor) throws Exception {
        var adapter = FabricAdapter.get();
        var level = test.getLevel();
        var world = actor.getWorld();
        test.assertTrue(actor.getInventoryBlockBag() == null, "Unexpected inventory bag");
        test.assertTrue(actor.getGameMode() == GameModes.SURVIVAL, "CoreMC mode default");
        weather(test, actor);
        test.assertTrue(adapter.toNativeWorld(world) == level && world.isValid(), "World identity");
        var platform = WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.GAME_HOOKS);
        test.assertTrue(platform.matchWorld(world) == world, "Platform world ownership");
        var pos = test.absolutePos(new BlockPos(2, 2, 2));
        BlockVector3 point = adapter.adapt(pos);
        test.assertTrue(adapter.toNativeBiome(world.getBiome(point)) == level.getBiome(pos).value(), "Biome");
        var chest = Blocks.CHEST.defaultBlockState();
        level.setBlockAndUpdate(pos, chest);
        var container = (Container) level.getBlockEntity(pos);
        container.setItem(0, new ItemStack(Items.DIAMOND, 7));
        var before = world.getFullBlock(point);
        container.setItem(0, new ItemStack(Items.STICK));
        test.assertTrue(adapter.toNativeBlockState(before.toImmutableState()) == chest, "Block state ID");
        test.assertTrue(world.setBlock(point, before, SideEffectSet.none()), "Same-state tile replacement");
        var slot = ((Container) level.getBlockEntity(pos)).getItem(0);
        test.assertTrue(slot.is(Items.DIAMOND) && slot.getCount() == 7, "Block entity snapshot");
        test.assertTrue(world.setBlock(point, adapter.fromNativeBlockState(Blocks.STONE.defaultBlockState())),
            "Block replacement");
        test.assertTrue(level.getBlockState(pos).is(Blocks.STONE), "Write did not reach the world");
        world.checkLoadedChunk(point);
        var stone = world.getBlock(point);
        test.assertTrue(world.canPlaceAt(point, stone), "Block placement check");
        var mask = world.createLiquidMask();
        test.assertTrue(!mask.test(point), "Stone accepted as liquid");
        level.setBlockAndUpdate(pos, Blocks.WATER.defaultBlockState());
        test.assertTrue(mask.test(point), "Water rejected as liquid");
        level.setBlockAndUpdate(pos, Blocks.DIRT.defaultBlockState());
        level.setBlockAndUpdate(pos.above(), Blocks.AIR.defaultBlockState());
        test.assertTrue(world.useItem(point, new BaseItem(ItemTypes.WOODEN_HOE), Direction.UP), "Hoe use");
        test.assertTrue(level.getBlockState(pos).is(Blocks.FARMLAND), "Missing hoe result");
        world.simulateBlockMine(point);
        test.assertTrue(level.getBlockState(pos).isAir(), "Mining failed");
        bag(test, stone, world.getBlock(point));
    }

    private static void bag(GameTestHelper test, BlockState stone, BlockState air) throws Exception {
        var bag = new BlockBag() {
            int fetched;
            int stored;
            @Override public void fetchBlock(BlockState state) throws OutOfBlocksException {
                if (++fetched == 1) throw new OutOfBlocksException();
            }
            @Override public void storeBlock(BlockState state, int amount) { stored += amount; }
            @Override public void flushChanges() {}
            @Override public void addSourcePosition(Location point) {}
            @Override public void addSingleSourcePosition(Location point) {}
        };
        bag.storeDroppedBlock(null);
        bag.storeDroppedBlock(air);
        bag.fetchPlacedBlock(air);
        test.assertTrue(bag.fetched == 0 && bag.stored == 0, "Air consumed inventory");
        bag.fetchPlacedBlock(stone);
        test.assertTrue(bag.fetched == 2 && bag.peekBlock(stone), "Fetch retry");
        bag.storeDroppedBlock(stone);
        test.assertTrue(bag.stored == 2 && bag.fetched == 3, "Bag balance");
    }

    private static void weather(GameTestHelper test, CoreMcPlayer actor) {
        var world = actor.getWorld();
        var data = test.getLevel().getServer().getWeatherData();
        int clear = data.getClearWeatherTime();
        int rain = data.getRainTime();
        int thunder = data.getThunderTime();
        boolean raining = data.isRaining();
        boolean thundering = data.isThundering();
        try {
            world.setWeather(WeatherTypes.CLEAR, 71);
            test.assertTrue(world.getWeather() == WeatherTypes.CLEAR && world.getRemainingWeatherDuration() == 71,
                "Clear weather");
            world.setWeather(WeatherTypes.RAIN, 21);
            test.assertTrue(world.getWeather() == WeatherTypes.RAIN && world.getRemainingWeatherDuration() == 21,
                "Rain");
            world.setWeather(WeatherTypes.THUNDER_STORM, 7);
            world.setWeather(WeatherTypes.RAIN, 22);
            world.setWeather(new WeatherType("clear"));
            test.assertTrue(world.getWeather() == WeatherTypes.THUNDER_STORM && world.getRemainingWeatherDuration() == 7,
                "Thunder precedence or noncanonical type");
            world.setWeather(WeatherTypes.CLEAR);
            test.assertTrue(world.getRemainingWeatherDuration() == 0, "Default duration");
        } finally {
            data.setClearWeatherTime(clear);
            data.setRainTime(rain);
            data.setThunderTime(thunder);
            data.setRaining(raining);
            data.setThundering(thundering);
        }
    }
}
