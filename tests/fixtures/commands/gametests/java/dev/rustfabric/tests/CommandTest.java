package dev.rustfabric.tests;

import com.mojang.brigadier.StringReader;
import java.util.concurrent.FutureTask;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.minecraft.commands.CommandBuildContext;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.commands.ServerPlayerSuggestionContext;
import net.minecraft.world.flag.FeatureFlagSet;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.level.GameType;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.fabricmc.fabric.api.event.player.AttackEntityCallback;
import net.fabricmc.fabric.api.event.player.UseEntityCallback;
import net.fabricmc.fabric.api.event.player.UseItemCallback;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.phys.EntityHitResult;
import net.minecraft.commands.ParseContext;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.HoverEvent;
import net.minecraft.network.chat.contents.TranslatableContents;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.world.phys.Vec3;
import net.minecraft.world.Container;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.block.Blocks;

public final class CommandTest {
    private static int observed(Commands commands, CommandSourceStack source) throws Exception {
        var parsed = commands.parseBox().parse("/rf_observed", ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        return parsed.getCommand().run(parsed);
    }

    @GameTest
    public void registration(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var source = server.createCommandSourceStack(level);
        observed(server.getCommands(), source);
        var event = CommandRegistrationCallback.EVENT.invoker();
        var empty = CommandBuildContext.simple(FeatureFlagSet.of());
        var first = new Commands(dispatcher ->
            event.register(dispatcher, empty, Commands.CommandSelection.DEDICATED));
        test.assertTrue(observed(first, source) == 2, "One dedicated registration with empty features");
        var second = new Commands(dispatcher ->
            event.register(dispatcher, Commands.createValidationContext(), Commands.CommandSelection.INTEGRATED));
        test.assertTrue(observed(second, source) == 7, "One integrated registration with full features");
        test.assertTrue(observed(first, source) == 0, "First dispatcher remains callable after replacement");
        test.succeed();
    }

    @GameTest
    public void destroyBlocks(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var pos = test.absolutePos(new BlockPos(1, 2, 1));
        var lamp = pos.east();
        var source = server.createCommandSourceStack(level).withPosition(Vec3.atCenterOf(pos));
        var chunk = level.getChunkAt(pos);
        var holder = level.getChunkSource().chunkMap.getUpdatingChunkIfPresent(chunk.getPos().pack());
        if (holder == null) throw new AssertionError("missing test chunk holder");
        var entity = net.minecraft.world.entity.item.ItemEntity.class;
        var box = new net.minecraft.world.phys.AABB(pos).inflate(0.5);
        for (String step : new String[] {"suppress", "destroy"}) {
            level.setBlockAndUpdate(pos, Blocks.DIRT.defaultBlockState());
            var parsed = server.getCommands().parseBox().parse("/rf_bulk updates " + step, ParseContext.of(source))
                .unpack().getTopContext().copyFor(source);
            holder.broadcastChanges(chunk);
            chunk.tryMarkSaved();
            try {
                test.assertTrue(parsed.getCommand().run(parsed) == 1, "destroy failed " + step);
                test.assertTrue(level.getBlockState(pos).isAir(), "dirt still present");
                test.assertTrue(chunk.isUnsaved(), "destroy did not dirty chunk");
                test.assertTrue(holder.hasChangesToBroadcast(), "destroy did not request client sync");
            } finally {
                chunk.markUnsaved();
            }
            var items = level.getEntitiesOfClass(entity, box, e -> e.getItem().is(Items.DIRT));
            test.assertTrue(items.size() == (step.equals("destroy") ? 1 : 0), "bad drops " + step);
        }
        level.setBlockAndUpdate(lamp, Blocks.REDSTONE_LAMP.defaultBlockState());
        level.setBlockAndUpdate(pos, Blocks.REDSTONE_BLOCK.defaultBlockState());
        var lit = net.minecraft.world.level.block.state.properties.BlockStateProperties.LIT;
        test.assertTrue(level.getBlockState(lamp).getValue(lit), "lamp did not turn on");
        var off = server.getCommands().parseBox().parse("/rf_bulk updates suppress", ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        test.assertTrue(off.getCommand().run(off) == 1, "power removal failed");
        test.succeedWhen(() -> {
            test.assertTrue(!level.getBlockState(lamp).getValue(lit), "lamp still powered");
            test.assertTrue(level.getBrightness(net.minecraft.world.level.LightLayer.BLOCK, lamp) < 15,
                "light did not fall after power removal");
        });
    }

    @GameTest
    public void blockUpdates(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var pos = test.absolutePos(new BlockPos(1, 2, 1));
        var lamp = pos.east();
        var source = server.createCommandSourceStack(level).withPosition(Vec3.atCenterOf(pos));
        var chunk = level.getChunkAt(pos);
        var holder = level.getChunkSource().chunkMap.getUpdatingChunkIfPresent(chunk.getPos().pack());
        if (holder == null) throw new AssertionError("missing test chunk holder");
        level.setBlockAndUpdate(pos, Blocks.CHEST.defaultBlockState());
        level.setBlockAndUpdate(pos.above(), Blocks.CHEST.defaultBlockState());
        ((Container) level.getBlockEntity(pos.above())).setItem(0, new ItemStack(Items.DIAMOND, 7));
        holder.broadcastChanges(chunk);
        test.assertTrue(!holder.hasChangesToBroadcast(), "tag setup was not flushed");
        var tag = server.getCommands().parseBox().parse("/rf_bulk updates tag", ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        test.assertTrue(tag.getCommand().run(tag) == 1, "tag-only update failed");
        test.assertTrue(holder.hasChangesToBroadcast(), "tag-only change did not request client sync");
        var stack = ((Container) level.getBlockEntity(pos)).getItem(0);
        test.assertTrue(stack.is(Items.DIAMOND) && stack.getCount() == 7, "tag-only change lost inventory");
        level.setBlockAndUpdate(pos.above(), Blocks.AIR.defaultBlockState());
        level.setBlockAndUpdate(pos, Blocks.AIR.defaultBlockState());
        level.setBlockAndUpdate(pos.below(), Blocks.AIR.defaultBlockState());
        level.setBlockAndUpdate(lamp, Blocks.REDSTONE_LAMP.defaultBlockState());
        var lit = net.minecraft.world.level.block.state.properties.BlockStateProperties.LIT;
        for (String step : new String[] {"validate", "quiet", "undo", "entities", "undo", "normal", "emit"}) {
            var parsed = server.getCommands().parseBox().parse("/rf_bulk updates " + step, ParseContext.of(source))
                .unpack().getTopContext().copyFor(source);
            // Use a clean starting flag to prove each actual write marks the chunk.
            // Restore it before leaving this synchronous step, even on failure.
            holder.broadcastChanges(chunk);
            test.assertTrue(!holder.hasChangesToBroadcast(), "setup not flushed before " + step);
            chunk.tryMarkSaved();
            try {
                test.assertTrue(parsed.getCommand().run(parsed) == 1, "update invocation " + step);
                if (!step.equals("validate")) {
                    test.assertTrue(chunk.isUnsaved(), "clean chunk after " + step);
                    test.assertTrue(holder.hasChangesToBroadcast(), "missing client sync after " + step);
                }
            } finally {
                chunk.markUnsaved();
            }
            var expected = switch (step) {
                case "quiet", "entities" -> Blocks.REDSTONE_BLOCK;
                case "emit" -> Blocks.GLOWSTONE;
                default -> Blocks.AIR;
            };
            test.assertTrue(level.getBlockState(pos).is(expected), "wrong state after " + step);
            if (!step.equals("emit")) {
                test.assertTrue(level.getBlockState(lamp).getValue(lit) == step.equals("normal"),
                    "unexpected lamp after " + step);
            }
        }
        test.succeedWhen(() -> test.assertTrue(
            level.getBrightness(net.minecraft.world.level.LightLayer.BLOCK, pos) == 15,
            "light did not reach the glowstone's emission"));
    }

    @GameTest
    public void generatedCalls(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var source = server.createCommandSourceStack(level);
        for (String value : new String[] {"generated -27", "generated bad", "generated 27",
                                         "level 27", "level bad", "level 27"}) {
            var command = server.getCommands().parseBox()
                .parse("/rf_bulk " + value, ParseContext.of(source))
                .unpack().getTopContext().copyFor(source);
            try {
                if (command.getCommand().run(command) != 27 || value.endsWith(" bad")) {
                    throw new AssertionError("wrong return from scoped Java call");
                }
            } catch (NumberFormatException expected) {
                if (!value.endsWith(" bad") || !expected.getMessage().contains("bad")) throw expected;
            }
        }
        test.succeed();
    }

    @GameTest
    public void translatedFeedback(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var messages = new java.util.ArrayList<Component>();
        var capture = new net.minecraft.commands.CommandSource() {
            public void sendSystemMessage(Component message) { messages.add(message); }
            public boolean acceptsSuccess() { return true; }
            public boolean acceptsFailure() { return true; }
            public boolean shouldInformAdmins() { return false; }
        };
        var source = server.createCommandSourceStack(level).withSource(capture);
        var parsed = server.getCommands().parseBox().parse("/rf_bulk styled", ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        if (parsed.getCommand().run(parsed) != 1 || messages.size() != 1) {
            throw new AssertionError("all feedback spans must arrive together");
        }
        var spans = messages.getFirst().getSiblings();
        var name = spans.getLast();
        var style = name.getStyle();
        if (spans.size() != 6 || !spans.getFirst().getString().equals("🪓")
                || !(name.getContents() instanceof TranslatableContents c)
                || !c.getKey().equals("biome.minecraft.desert")
                || !(style.getHoverEvent() instanceof HoverEvent.ShowText tip)
                || !tip.value().getString().equals("minecraft:desert")
                || style.getColor() == null || style.getColor().getValue() != 0xff55ff) {
            throw new AssertionError("translated feedback did not preserve keys, color and hover");
        }
        var key = spans.get(4).getStyle();
        if (!(key.getHoverEvent() instanceof HoverEvent.ShowText translated)
                || !(translated.value().getContents() instanceof TranslatableContents translation)
                || !translation.getKey().equals("block.minecraft.stone")
                || !(key.getClickEvent() instanceof net.minecraft.network.chat.ClickEvent.CopyToClipboard copy)
                || !copy.value().equals("minecraft:stone")) {
            throw new AssertionError("expected localized tooltip with independent copy action");
        }
        var empty = spans.get(1).getStyle().getHoverEvent();
        if (!(empty instanceof HoverEvent.ShowText blank) || !blank.value().getString().isEmpty()) {
            throw new AssertionError("expected empty tooltip");
        }
        var help = spans.get(2).getStyle();
        if (!(help.getHoverEvent() instanceof HoverEvent.ShowText tooltip)
                || !(help.getClickEvent() instanceof net.minecraft.network.chat.ClickEvent.RunCommand click)
                || !click.command().equals("/help") || !help.isUnderlined()) {
            throw new AssertionError("missing hover or action");
        }
        var parts = tooltip.value().getSiblings();
        if (parts.size() != 2 || !parts.getFirst().getString().equals("Click ")
                || !parts.getLast().getString().equals("🛠")
                || parts.getLast().getStyle().getColor().getValue() != 0x55ff55) {
            throw new AssertionError("tooltip did not retain text and colors");
        }
        malformedFeedback(source);
        test.assertTrue(messages.size() == 1, "malformed feedback leaked a message");

        messages.clear();
        var utf16 = server.getCommands().parseBox().parse("/rf_bulk utf16", ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        test.assertTrue(utf16.getCommand().run(utf16) == 1, "UTF-16 command failed");
        test.assertTrue(messages.size() == 3, "missing literal feedback");
        String[] expected = {"", "\ud83d\0\ude00😀", "β\0😀"};
        for (int i = 0; i < expected.length; i++) {
            var message = messages.get(i);
            test.assertTrue(message.getString().equals(expected[i]), "changed code units at " + i);
            var color = message.getStyle().getColor();
            test.assertTrue(color != null && color.getValue() == (i == 2 ? 0x654321 : 0x123456),
                "changed feedback color at " + i);
        }
        test.succeed();
    }

    private static void malformedFeedback(net.minecraft.commands.CommandSourceStack source) throws Exception {
        var adapter = Class.forName("dev.rustfabric.rust_0fabric_0commands.ServerCommands");
        var constructor = adapter.getDeclaredConstructor(net.minecraft.commands.CommandSourceStack.class);
        constructor.setAccessible(true);
        var context = constructor.newInstance(source);
        var reply = adapter.getDeclaredMethod("replyRich", String.class, int[].class);
        reply.setAccessible(true);
        for (int[] runs : new int[][] {
                {1, 2, 2, -1, 1},
                {1, 2, 2, -1, -1, 512},
                {1, 2, 2, -1, -1, 384},
                {1, -1, 2, -1, -1, 256},
                {1, 2, 2, -1, 0, 256},
                {1, 2, 2, -1, -1, 128},
                {1, 2, 2, -1, Integer.MAX_VALUE, 128},
                {1, 2, 2, -1, 1, 128},
                {1, 2, 2, -1, 0, 128},
                {1, 2, 2, -1, 1, 128, 0, -1},
                {1, 2, 2, -1, 1, 128, 3, -1},
                {1, 2, 2, -1, 1, 128, 2, -2},
                {1, 2, 2, -1, 1, 128, 2, 0x1000000}
        }) {
            try {
                reply.invoke(context, "ab", runs);
                throw new AssertionError("invalid feedback accepted");
            } catch (java.lang.reflect.InvocationTargetException expected) {
                if (!(expected.getCause() instanceof IllegalArgumentException)) throw expected;
            }
        }
    }

    @GameTest
    public void player(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var player = test.makeMockServerPlayer(net.minecraft.world.level.GameType.SURVIVAL);
        var source = server.createCommandSourceStack(level).withEntity(player);
        var parsed = server.getCommands().parseBox().parse("/rf_bulk player", ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        if (parsed.getCommand().run(parsed) != 1) throw new AssertionError("player invocation");
        var stack = player.getInventory().getItem(1);
        if (!player.getMainHandItem().is(Items.WOODEN_AXE)
                || !stack.is(Items.DIRT) || stack.getCount() != 8) {
            throw new AssertionError("command inventory changes were not visible");
        }
        var decision = net.fabricmc.fabric.api.event.player.AttackBlockCallback.EVENT.invoker()
            .interact(player, level, net.minecraft.world.InteractionHand.MAIN_HAND,
                player.blockPosition(), net.minecraft.core.Direction.UP);
        if (decision != net.minecraft.world.InteractionResult.SUCCESS
                || !player.getInventory().getItem(2).is(Items.STICK)) {
            throw new AssertionError("event actor context or inventory changes missing");
        }
        var hit = new net.minecraft.world.phys.BlockHitResult(player.position(),
                net.minecraft.core.Direction.EAST, player.blockPosition(), false);
        var used = net.fabricmc.fabric.api.event.player.UseBlockCallback.EVENT.invoker()
                .interact(player, level, net.minecraft.world.InteractionHand.MAIN_HAND, hit);
        if (used != net.minecraft.world.InteractionResult.CONSUME) {
            throw new AssertionError("event view access did not recover after borrowing the actor");
        }
        test.succeed();
    }

    @GameTest
    public void dispatch(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var pos = test.absolutePos(new BlockPos(1, 2, 1));
        var source = server.createCommandSourceStack(level).withPosition(Vec3.atCenterOf(pos));
        String command = "//rf_bulk alpha β  γ";
        var guest = source.withPermission(PermissionSet.NO_PERMISSIONS);
        server.getCommands().performPrefixedCommand(guest, command);
        // Invoke the parsed node directly, bypassing both Brigadier guards.
        var parsed = server.getCommands().parseBox().parse("/rf_bulk", ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        var handler = parsed.getCommand();
        if (handler.run(parsed.copyFor(guest)) != 0) throw new AssertionError("guest invocation");
        var worker = new FutureTask<>(() -> handler.run(parsed));
        Thread.startVirtualThread(worker);
        if (worker.get() != 0) throw new AssertionError("off-thread invocation");
        int expected = 14;
        for (var raw : new String[] {"/rf_short β", "/rf_all"}) {
            var alias = server.getCommands().parseBox().parse(raw, ParseContext.of(source))
                .unpack().getTopContext().copyFor(source);
            if (alias.getCommand().run(alias.copyFor(guest)) != 0) {
                throw new AssertionError("guest group permission " + raw);
            }
            if (alias.getCommand().run(alias) != expected++) throw new AssertionError("operator group " + raw);
        }
        var prefixed = new StringReader("//rf_short β");
        prefixed.skip();
        var direct = server.getCommands().parseBox().parse(prefixed, ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        if (direct.getCommand().run(direct) != 14) throw new AssertionError("skipped slash");
        var player = (ServerPlayer) test.makeMockServerPlayer(GameType.CREATIVE);
        var hand = InteractionHand.MAIN_HAND;
        // Exercise each newly registered adapter before another successful
        // event could incidentally install the new subscription.
        var activate = server.getCommands().parseBox().parse("/rf_late success", ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        if (activate.getCommand().run(activate) != Integer.MIN_VALUE) throw new AssertionError("signed minimum");
        if (UseItemCallback.EVENT.invoker().interact(player, level, hand) != InteractionResult.SUCCESS_SERVER) {
            throw new AssertionError("first listener after command");
        }
        var maximum = server.getCommands().parseBox().parse("/rf_late maximum", ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        if (maximum.getCommand().run(maximum) != Integer.MAX_VALUE) throw new AssertionError("signed maximum");
        var failing = server.getCommands().parseBox().parse("/rf_late fail", ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        try {
            failing.getCommand().run(failing);
            throw new AssertionError("callback failure swallowed");
        } catch (RuntimeException expectedFailure) {
            if (AttackEntityCallback.EVENT.invoker().interact(player, level, hand, player, null)
                    != InteractionResult.FAIL) throw new AssertionError("first listener after error", expectedFailure);
        }
        for (String mode : new String[] {"omit", "keep"}) {
            String line = "//rf_paths 😀 " + mode + " #air";
            var request = new StringReader(line);
            request.skip();
            var matches = server.getCommands().suggestionBox()
                .parse(request, new ServerPlayerSuggestionContext(player)).computeSuggestions().join().getList();
            var expectedNames = mode.equals("keep") ? java.util.List.of("#air", "#air_only")
                : java.util.List.of("#air_only");
            if (!matches.stream().map(m -> m.getText()).toList().equals(expectedNames)
                    || matches.stream().anyMatch(m -> m.getRange().getStart() != line.indexOf('#')
                        || m.getRange().getEnd() != line.length())) {
                throw new AssertionError("Exact spelling " + mode + " " + matches);
            }
        }
        var input = "//rf_paths 😀 β \"two wo";
        var reader = new StringReader(input);
        reader.skip();
        var completions = server.getCommands().suggestionBox()
            .parse(reader, new ServerPlayerSuggestionContext(player)).computeSuggestions().join().getList();
        if (completions.size() != 1 ||
                !completions.getFirst().apply(input).equals("//rf_paths 😀 β \"two words.schem\"")) {
            throw new AssertionError("Unicode replacement range " + completions);
        }
        if (UseEntityCallback.EVENT.invoker().interact(player, level, hand, player, new EntityHitResult(player))
                != InteractionResult.SUCCESS) throw new AssertionError("first listener after suggestions");
        server.getCommands().performPrefixedCommand(source, command);
        server.getCommands().performPrefixedCommand(source, "execute positioned ~ ~ ~ run /rf_bulk");
        server.getCommands().performPrefixedCommand(source, "execute positioned ~ ~ ~ run /rf_bulk   space  β");
        compareSections(test, pos.offset(-9, -8, -11));
        compareSections(test, pos.atY(level.getMinY() - 1));
        level.setBlockAndUpdate(pos, Blocks.CHEST.defaultBlockState());
        ((Container) level.getBlockEntity(pos)).setItem(0, new ItemStack(Items.DIAMOND, 7));
        server.getCommands().performPrefixedCommand(source, "//rf_bulk entities");
        for (var at : new BlockPos[] {pos, pos.above()}) {
            var stack = ((Container) level.getBlockEntity(at)).getItem(0);
            if (!stack.is(Items.DIAMOND) || stack.getCount() != 7) {
                throw new AssertionError("missing block entity inventory at " + at);
            }
        }
        test.succeed();
    }

    // All three extents cross section boundaries. Run the parsed command
    // directly to compare every state without the chat packet size limit.
    private static void compareSections(GameTestHelper test, BlockPos start) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var source = server.createCommandSourceStack(level).withPosition(Vec3.atCenterOf(start));
        var input = new StringBuilder("/rf_bulk sections");
        var at = new BlockPos.MutableBlockPos();
        for (int y = 0; y < 17; ++y) {
            for (int z = 0; z < 23; ++z) {
                for (int x = 0; x < 19; ++x) {
                    at.set(start.getX() + x, start.getY() + y, start.getZ() + z);
                    int id = level.isInWorldBounds(at)
                        ? net.minecraft.world.level.block.Block.getId(level.getBlockState(at)) : -1;
                    input.append(' ').append(id);
                }
            }
        }
        var command = server.getCommands().parseBox().parse(input.toString(), ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        if (command.getCommand().run(command) != 1) throw new AssertionError("state mismatch at " + start);
    }
}
