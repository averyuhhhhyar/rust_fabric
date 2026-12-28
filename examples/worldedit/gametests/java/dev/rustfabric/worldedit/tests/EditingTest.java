// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.tests;

import com.mojang.brigadier.StringReader;
import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalSession;
import java.util.ArrayList;
import java.util.UUID;
import java.util.function.Consumer;
import net.minecraft.commands.ParseContext;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.world.Container;
import net.minecraft.world.entity.decoration.ArmorStand;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.phys.Vec3;

public final class EditingTest {
    @GameTest
    public void commandHistory(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var center = test.absolutePos(new BlockPos(2, 2, 2));
        var source = server.createCommandSourceStack(level).withPosition(Vec3.atCenterOf(center));
        Consumer<String> run = text -> server.getCommands().performPrefixedCommand(source, text);
        var other = center.offset(1, 1, 1);
        String first = center.getX() + "," + center.getY() + "," + center.getZ();
        // Console has no implicit world or player position. A selection made
        // before an explicit override must not permit a write.
        var original = level.getBlockState(center);
        run.accept("//pos1 " + first);
        run.accept("//pos2 " + first);
        run.accept("//set obsidian");
        if (!level.getBlockState(center).equals(original)) {
            throw new AssertionError("console selected a world implicitly");
        }
        var save = (net.minecraft.world.level.storage.ServerLevelData) level.getLevelData();
        var types = server.registryAccess().lookupOrThrow(
            net.minecraft.core.registries.Registries.DIMENSION_TYPE);
        run.accept("//world \"" + save.getLevelName() + "_" + types.getKey(level.dimensionType()) + "\"");
        run.accept("//pos1 " + first);
        run.accept("//pos2 " + other.getX() + "," + other.getY() + "," + other.getZ());
        run.accept("//set stone");
        check(test, center, Blocks.STONE);
        check(test, other, Blocks.STONE);
        server.getCommands().performPrefixedCommand(source.withPermission(PermissionSet.NO_PERMISSIONS),
            "//set obsidian");
        check(test, center, Blocks.STONE);
        // The stock wrapper passes the complete command into Piston, which
        // cannot resolve an outer vanilla execute literal.
        run.accept("/execute positioned ~ ~ ~ run /set obsidian");
        check(test, center, Blocks.STONE);

        // A network reader may still contain a skipped slash. It is direct,
        // and an alias must accept exactly the same arguments as the primary.
        var reader = new StringReader("//rep stone oak_log[axis=z]");
        reader.skip();
        var direct = server.getCommands().parseBox().parse(reader, ParseContext.of(source))
            .unpack().getTopContext().copyFor(source);
        var root = direct.getRootNode();
        for (String name : new String[] {"rustedit", "re", "worldedit", "we", "/re", "/perf", "tool"}) {
            test.assertTrue(root.getChild(name) != null, "Missing supported command " + name);
        }
        // Dispatcher literals omit only the leading chat slash.
        for (String name : new String[] {"/fast", "/reorder", "none", "selwand", "/selwand",
                "navwand", "/navwand", "info", "tree", "repl", "cycler", "floodfill", "flood",
                "deltree", "farwand", "lrbuild", "/lrbuild"}) {
            for (String prefix : new String[] {"", "worldedit:", "rustedit:"}) {
                test.assertTrue(root.getChild(prefix + name) == null, "Deprecated command " + prefix + name);
            }
        }
        System.out.println("RF_COMMAND_ROOTS retained tools and edit aliases, removed deprecated roots OK");
        direct.getCommand().run(direct);
        check(test, center, Blocks.OAK_LOG);
        run.accept("//undo");
        check(test, other, Blocks.STONE);
        run.accept("/redo");
        check(test, other, Blocks.OAK_LOG);
        run.accept("//sphere gold_block 1");
        check(test, center, Blocks.GOLD_BLOCK);
        check(test, center.west(), Blocks.GOLD_BLOCK);
        check(test, other, Blocks.OAK_LOG);
        run.accept("//undo");
        check(test, center, Blocks.OAK_LOG);
        run.accept("//fill glass 1");
        check(test, center, Blocks.GLASS);
        check(test, center.east(), Blocks.OAK_LOG);
        run.accept("//pos2 " + first);
        level.setBlockAndUpdate(center, Blocks.CHEST.defaultBlockState());
        var chest = (Container) level.getBlockEntity(center);
        chest.setItem(0, new ItemStack(Items.DIAMOND, 7));
        run.accept("//copy");
        run.accept("//set stone");
        check(test, center, Blocks.STONE);
        run.accept("//undo");
        checkChest(test, center);
        run.accept("//redo");
        check(test, center, Blocks.STONE);
        run.accept("//paste");
        checkChest(test, center);
        run.accept("//cut");
        check(test, center, Blocks.AIR);
        run.accept("//rotate 90");
        run.accept("//paste -o");
        checkChest(test, center);
        String schematic = "rf_chest_" + java.util.UUID.randomUUID();
        run.accept("//schem save " + schematic);
        run.accept("//schematic save -f " + schematic);
        run.accept("/clearclipboard");
        run.accept("//set glass");
        check(test, center, Blocks.GLASS);
        run.accept("/schem load " + schematic + ".schem");
        run.accept("//paste");
        checkChest(test, center);
        run.accept("//schem delete " + schematic + ".schem");
        run.accept("/clearclipboard");
        mountedClipboard(test, run, center.above(8));
        interruptedRemoval(test, run, center.above(8));
        deformation(test, run, center);
        treePlacement(test, run, center.above(20));
        sideEffects(test, run, center.above(20));
        weather(test, run, center.above(20));
        changeLimit(test, run, center.above(20));
        limitedLine(test, run, center.above(20));
        buriedTreasure(test, run, center);
        fastNeighbors(test, run, center);
        run.accept("//world");
        System.out.println("worldedit:command-history-ok");
        test.succeed();
    }

    // Keep the same low cell bits as the original five-block operation
    // at 30,160,30. The last survivor crosses the chunk edge at X=32.
    // A live player can still choose the ordering through the session API.
    @SuppressWarnings("deprecation")
    static void batchNeighbors(GameTestHelper test, Consumer<String> run, BlockPos origin, LocalSession session) {
        var previous = session.getReorderMode();
        var level = test.getLevel();
        var first = new BlockPos((origin.getX() & ~63) + 30, 160, (origin.getZ() & ~63) + 30);
        var last = first.offset(4, 0, 0);
        var middle = first.offset(2, 0, 0);
        for (var pos : BlockPos.betweenClosed(first.below(), last)) check(test, pos, Blocks.AIR);
        try {
            run.accept("//pos1 " + first.getX() + ",160," + first.getZ());
            run.accept("//pos2 " + last.getX() + ",160," + last.getZ());
            for (var mode : new EditSession.ReorderMode[] {
                    EditSession.ReorderMode.NONE, EditSession.ReorderMode.MULTI_STAGE}) {
                session.setReorderMode(mode);
                for (var pos : BlockPos.betweenClosed(first, last)) {
                    level.setBlockAndUpdate(pos, Blocks.STONE.defaultBlockState());
                }
                for (String command : new String[] {"//set snow[layers=3]", "//redo"}) {
                    run.accept(command);
                    for (var pos : BlockPos.betweenClosed(first, last)) {
                        check(test, pos, pos.equals(middle) ? Blocks.SNOW : Blocks.AIR);
                    }
                    run.accept("//undo");
                    for (var pos : BlockPos.betweenClosed(first, last)) check(test, pos, Blocks.STONE);
                }
            }
            // Redo must rebuild the batch in request order. Inserting its
            // physical output order a second time changes a collision chain.
            session.setReorderMode(EditSession.ReorderMode.NONE);
            for (int x : new int[] {1, 3}) {
                level.setBlockAndUpdate(first.offset(x, -1, 0), Blocks.STONE.defaultBlockState());
            }
            for (String action : new String[] {"//set snow[layers=3]", "//redo"}) {
                run.accept(action);
                for (var pos : BlockPos.betweenClosed(first, last)) {
                    check(test, pos, pos.equals(last) ? Blocks.AIR : Blocks.SNOW);
                }
                run.accept("//undo");
                for (var pos : BlockPos.betweenClosed(first, last)) check(test, pos, Blocks.STONE);
            }
            // The second set includes a request for an already identical
            // layer. Undo restores that layer even if adjacent writes remove it.
            var start = first.offset(1, 0, 1);
            var end = first.offset(2, 0, 2);
            for (var pos : BlockPos.betweenClosed(start.below(), end)) check(test, pos, Blocks.AIR);
            try {
                for (int z = 1; z <= 2; z++) {
                    level.setBlockAndUpdate(first.offset(1, 0, z), Blocks.STONE.defaultBlockState());
                }
                run.accept("//pos1 " + start.getX() + ",160," + start.getZ());
                run.accept("//pos2 " + end.getX() + ",160," + end.getZ());
                for (String action : new String[] {"//set snow[layers=3]", "//set snow[layers=3]",
                        "//undo", "//redo", "//undo"}) {
                    run.accept(action);
                    for (var pos : BlockPos.betweenClosed(start, end)) {
                        check(test, pos, pos.equals(start) ? Blocks.SNOW : Blocks.AIR);
                    }
                }
            } finally {
                for (var pos : BlockPos.betweenClosed(start, end)) {
                    level.setBlockAndUpdate(pos, Blocks.AIR.defaultBlockState());
                }
            }
        } finally {
            for (int x : new int[] {1, 3}) {
                level.setBlockAndUpdate(first.offset(x, -1, 0), Blocks.AIR.defaultBlockState());
            }
            for (var pos : BlockPos.betweenClosed(first, last)) {
                level.setBlockAndUpdate(pos, Blocks.AIR.defaultBlockState());
            }
            session.setReorderMode(previous);
        }
    }

    // FAST places the entire line before simulating the first neighbor.
    // Immediate updates leave a floating end layer at a different position.
    private static void fastNeighbors(GameTestHelper test, Consumer<String> run, BlockPos origin) {
        var level = test.getLevel();
        var chunk = net.minecraft.world.level.ChunkPos.containing(origin);
        var first = new BlockPos(chunk.getBlockX(14), level.getMaxY() - 16, chunk.getBlockZ(10));
        var last = first.offset(4, 0, 0);
        var before = new java.util.HashMap<BlockPos, net.minecraft.world.level.block.state.BlockState>();
        for (var pos : BlockPos.betweenClosed(first.below(), last)) {
            before.put(pos.immutable(), level.getBlockState(pos));
        }
        try {
            before.keySet().forEach(pos -> level.setBlockAndUpdate(pos, Blocks.AIR.defaultBlockState()));
            run.accept("//pos1 " + first.getX() + "," + first.getY() + "," + first.getZ());
            run.accept("//pos2 " + last.getX() + "," + last.getY() + "," + last.getZ());
            run.accept("//set glowstone");
            for (var pos : BlockPos.betweenClosed(first, last)) {
                check(test, pos, Blocks.GLOWSTONE);
                test.assertTrue(level.getBlockState(pos).getLightEmission() == 15, "missing light at " + pos);
            }
            run.accept("//set snow[layers=3]");
            for (var pos : BlockPos.betweenClosed(first, last)) check(test, pos, Blocks.AIR);
            run.accept("//undo");
            for (var pos : BlockPos.betweenClosed(first, last)) check(test, pos, Blocks.GLOWSTONE);
            run.accept("//redo");
            for (var pos : BlockPos.betweenClosed(first, last)) check(test, pos, Blocks.AIR);
            // With validation enabled the prior state must not replace
            // either the requested snow layer or the glowstone on undo.
            run.accept("//perf validation on");
            try {
                run.accept("//set glowstone");
                run.accept("//set snow[layers=3]");
                for (var pos : BlockPos.betweenClosed(first, last)) check(test, pos, Blocks.AIR);
                run.accept("//undo");
                for (var pos : BlockPos.betweenClosed(first, last)) check(test, pos, Blocks.GLOWSTONE);
                run.accept("//redo");
                for (var pos : BlockPos.betweenClosed(first, last)) check(test, pos, Blocks.AIR);
            } finally {
                run.accept("//perf validation off");
            }
            for (var pos : BlockPos.betweenClosed(first.below(), last.below())) {
                level.setBlockAndUpdate(pos, Blocks.STONE.defaultBlockState());
            }
            run.accept("//set torch");
            for (var pos : BlockPos.betweenClosed(first, last)) check(test, pos, Blocks.TORCH);
            run.accept("//undo");
            for (var pos : BlockPos.betweenClosed(first, last)) check(test, pos, Blocks.AIR);
        } finally {
            before.forEach((pos, state) -> level.setBlockAndUpdate(pos, state));
        }
    }

    private static ArrayList<ArmorStand> stands(GameTestHelper test, String tag) {
        var result = new ArrayList<ArmorStand>();
        for (var entity : test.getLevel().getAllEntities()) {
            if (entity instanceof ArmorStand stand && !stand.isRemoved() && stand.entityTags().contains(tag)) {
                result.add(stand);
            }
        }
        return result;
    }

    private static String standPosition(BlockPos base) {
        // Far from the origin, Double.toString switches to exponents that vanilla rejects.
        return String.format(java.util.Locale.ROOT, "%.1f %d %.1f",
            base.getX() + 0.5, base.getY() + 1, base.getZ() + 0.5);
    }

    // Model a removal callback that fails only after the world accepted the
    // mutation. The source and the block written before it must both undo.
    private static void interruptedRemoval(GameTestHelper test, Consumer<String> run, BlockPos base) {
        var level = test.getLevel();
        var before = level.getBlockState(base);
        String tag = "rf_removed_" + UUID.randomUUID();
        var source = new ArmorStand(level, base.getX() + 0.5, base.getY() + 1, base.getZ() + 0.5) {
            @Override public void onRemoval(RemovalReason reason) {
                super.onRemoval(reason);
                if (reason == RemovalReason.KILLED) throw new IllegalStateException("Expected late removal callback");
            }
        };
        source.addTag(tag);
        source.setNoGravity(true);
        try {
            level.setBlockAndUpdate(base, Blocks.STONE.defaultBlockState());
            if (!level.addFreshEntity(source)) throw new AssertionError("Could not spawn test stand");
            run.accept("//pos1 " + base.getX() + "," + base.getY() + "," + base.getZ());
            run.accept("//pos2 " + base.getX() + "," + (base.getY() + 1) + "," + base.getZ());
            run.accept("//cut -e");
            check(test, base, Blocks.AIR);
            if (!source.isRemoved() || !stands(test, tag).isEmpty())
                throw new AssertionError("Expected removal before failure");
            run.accept("//undo");
            check(test, base, Blocks.STONE);
            var restored = stands(test, tag);
            if (restored.size() != 1 || restored.getFirst() == source)
                throw new AssertionError("Lost removal from cut history");
            run.accept("//redo");
            check(test, base, Blocks.AIR);
            if (!stands(test, tag).isEmpty()) throw new AssertionError("Redo left restored stand");
        } finally {
            for (var stand : stands(test, tag)) stand.discard();
            level.setBlockAndUpdate(base, before);
            run.accept("/clearclipboard");
        }
    }

    private static void mountedClipboard(GameTestHelper test, Consumer<String> run, BlockPos base) {
        var level = test.getLevel();
        var before = level.getBlockState(base);
        String tag = "rf_mount_" + UUID.randomUUID();
        try {
            level.setBlockAndUpdate(base, Blocks.GLASS.defaultBlockState());
            run.accept("//pos1 " + base.getX() + "," + base.getY() + "," + base.getZ());
            run.accept("//pos2 " + base.getX() + "," + (base.getY() + 1) + "," + base.getZ());
            run.accept("//copy");
            level.setBlockAndUpdate(base, Blocks.STONE.defaultBlockState());
            run.accept("/summon minecraft:armor_stand " + standPosition(base)
                + " {Tags:['" + tag + "'],NoGravity:1b,Passengers:["
                + "{id:'minecraft:armor_stand',Tags:['" + tag + "'],NoGravity:1b}]}");
            var pair = stands(test, tag);
            if (pair.size() != 2) throw new AssertionError("Expected two test stands");
            var rider = pair.stream().filter(ArmorStand::isPassenger).findFirst().orElseThrow();
            var vehicle = rider.getVehicle();
            if (!pair.contains(vehicle)) throw new AssertionError("Missing vehicle");
            for (var command : java.util.List.of("//cut -e", "//move -e 1 east")) {
                run.accept(command);
                check(test, base, Blocks.STONE);
                if (rider.getVehicle() != vehicle || rider.isRemoved() || vehicle.isRemoved()
                        || stands(test, tag).size() != 2) {
                    throw new AssertionError("Mounted entities changed after " + command);
                }
            }
            // Rejected operations must preserve the earlier block-only copy.
            run.accept("//paste -o");
            check(test, base, Blocks.GLASS);
            run.accept("//undo");
            check(test, base, Blocks.STONE);
            run.accept("//copy -e");
            run.accept("//paste -eo");
            var copies = stands(test, tag);
            copies.removeAll(pair);
            if (copies.size() != 2) throw new AssertionError("Missing mounted copy");
            var passenger = copies.stream().filter(ArmorStand::isPassenger).findFirst().orElseThrow();
            if (!copies.contains(passenger.getVehicle())) throw new AssertionError("Missing copied vehicle");
            run.accept("//undo");
            if (!stands(test, tag).equals(pair) || rider.getVehicle() != vehicle)
                throw new AssertionError("Passenger left behind after undo");
            run.accept("//redo");
            var again = stands(test, tag);
            again.removeAll(pair);
            if (again.size() != 2 || again.stream().anyMatch(copies::contains)
                    || again.stream().noneMatch(e -> again.contains(e.getVehicle())))
                throw new AssertionError("Missing fresh group after redo");

            // A tracked rider can acquire a foreign passenger between paste
            // and undo. The whole group must remain intact until detached.
            var parent = again.stream().filter(ArmorStand::isPassenger).findFirst().orElseThrow();
            run.accept("/summon minecraft:armor_stand " + standPosition(base)
                + " {Tags:['" + tag + "'],NoGravity:1b}");
            var extra = stands(test, tag).stream().filter(e -> !pair.contains(e) && !again.contains(e))
                .findFirst().orElseThrow();
            if (!extra.startRiding(parent, true, true)) throw new AssertionError("Could not attach test passenger");
            run.accept("//undo");
            if (extra.getVehicle() != parent || !again.contains(parent.getVehicle()) || stands(test, tag).size() != 5)
                throw new AssertionError("Undo touched an unrelated rider");
            extra.stopRiding();
            run.accept("//undo");
            if (stands(test, tag).size() != 3 || extra.isRemoved() || rider.getVehicle() != vehicle)
                throw new AssertionError("Could not retry group removal after dismount");
        } finally {
            for (var stand : stands(test, tag)) stand.discard();
            level.setBlockAndUpdate(base, before);
            run.accept("/clearclipboard");
        }
    }

    private static void buriedTreasure(GameTestHelper test, Consumer<String> run, BlockPos origin)
            throws Exception {
        var level = test.getLevel();
        var chunk = net.minecraft.world.level.ChunkPos.containing(origin);
        var chest = new BlockPos(chunk.getBlockX(9), level.getMaxY() - 10, chunk.getBlockZ(9));
        var support = chest.below();
        var original = level.getBlockState(support);
        level.setBlockAndUpdate(support, Blocks.STONE.defaultBlockState());
        var before = new java.util.HashMap<BlockPos, net.minecraft.world.level.block.state.BlockState>();
        for (var p : BlockPos.betweenClosed(chest.offset(-1, -1, -1), chest.offset(1, 1, 1))) {
            before.put(p.immutable(), level.getBlockState(p));
        }
        Runnable unchanged = () -> before.forEach((pos, state) ->
            test.assertTrue(level.getBlockState(pos) == state, "unexpected change at " + pos));
        try {
            var api = Class.forName("dev.rustfabric.worldedit.FeaturePlacement");
            var generate = api.getMethod("generate", net.minecraft.server.level.ServerLevel.class,
                String.class, String.class, int.class, int.class, int.class);
            var plan = (byte[]) generate.invoke(null, level, "structure", "minecraft:buried_treasure",
                chest.getX(), chest.getY(), chest.getZ());
            checkPlacement(plan, chest, Blocks.CHEST, 1);
            unchanged.run();
            dev.rustfabric.worldedit.GenerationLive.treasure(test, chest, plan);
            unchanged.run();
            run.accept("//pos1 " + chest.getX() + "," + chest.getY() + "," + chest.getZ());
            run.accept("//structure buried_treasure");
            check(test, chest, Blocks.CHEST);
            var entity = (net.minecraft.world.level.block.entity.ChestBlockEntity) level.getBlockEntity(chest);
            test.assertTrue(entity.getLootTable() != null, "missing buried treasure loot table");
            run.accept("//undo");
            unchanged.run();
        } finally {
            before.forEach((pos, state) -> level.setBlockAndUpdate(pos, state));
            level.setBlockAndUpdate(support, original);
        }
    }

    private static void limitedLine(GameTestHelper test, Consumer<String> run, BlockPos first) {
        // A slope of (1, 2, 1) gives every other coordinate the same low
        // ten hash bits. Exercise the JDK's tree bins and its second set
        // traversal at thickness zero, without relying on a fixed origin.
        record Point(int x, int y, int z) {
            BlockPos pos() {
                return new BlockPos(x, y, z);
            }
        }
        var level = test.getLevel();
        var saved = new java.util.LinkedHashMap<BlockPos, net.minecraft.world.level.block.state.BlockState>();
        var path = new java.util.HashSet<Point>();
        var last = first.offset(14, 28, 14);
        try {
            for (int y = 0; y <= 28; y++) {
                var p = first.offset((y + 1) / 2, y, (y + 1) / 2);
                saved.put(p, level.getBlockState(p));
                level.setBlockAndUpdate(p, Blocks.AIR.defaultBlockState());
                path.add(new Point(p.getX(), p.getY(), p.getZ()));
            }
            var filled = new java.util.HashSet<Point>();
            for (var point : path) {
                filled.add(point);
            }
            var expected = filled.iterator();
            var a = expected.next().pos();
            var b = expected.next().pos();
            run.accept("//pos1 " + first.getX() + "," + first.getY() + "," + first.getZ());
            run.accept("//pos2 " + last.getX() + "," + last.getY() + "," + last.getZ());
            run.accept("//limit 2");
            for (int repeat = 0; repeat < 2; repeat++) {
                run.accept("//line stone");
                for (var p : saved.keySet()) {
                    check(test, p, p.equals(a) || p.equals(b) ? Blocks.STONE : Blocks.AIR);
                }
                run.accept("//undo");
                saved.keySet().forEach(p -> check(test, p, Blocks.AIR));
            }
        } finally {
            run.accept("//limit");
            saved.forEach(level::setBlockAndUpdate);
        }
    }

    private static void changeLimit(GameTestHelper test, Consumer<String> run, BlockPos first) {
        var level = test.getLevel();
        var second = first.east();
        var oldFirst = level.getBlockState(first);
        var oldSecond = level.getBlockState(second);
        try {
            level.setBlockAndUpdate(first, Blocks.AIR.defaultBlockState());
            level.setBlockAndUpdate(second, Blocks.AIR.defaultBlockState());
            run.accept("//pos1 " + first.getX() + "," + first.getY() + "," + first.getZ());
            run.accept("//pos2 " + second.getX() + "," + second.getY() + "," + second.getZ());
            run.accept("//limit 1");
            run.accept("//set stone");
            check(test, first, Blocks.STONE);
            check(test, second, Blocks.AIR);
            run.accept("//undo");
            check(test, first, Blocks.AIR);
            run.accept("//limit 0");
            run.accept("//set stone");
            check(test, first, Blocks.AIR);
            run.accept("//limit");
            run.accept("//set stone");
            check(test, first, Blocks.STONE);
            check(test, second, Blocks.STONE);
            run.accept("//undo");
            check(test, first, Blocks.AIR);
            check(test, second, Blocks.AIR);
        } finally {
            level.setBlockAndUpdate(first, oldFirst);
            level.setBlockAndUpdate(second, oldSecond);
        }
    }

    private static void weather(GameTestHelper test, Consumer<String> run, BlockPos origin) {
        var level = test.getLevel();
        var before = new java.util.HashMap<BlockPos, net.minecraft.world.level.block.state.BlockState>();
        for (var p : BlockPos.betweenClosed(origin.offset(-1, 0, -1), origin.offset(1, 2, 1))) {
            before.put(p.immutable(), level.getBlockState(p));
        }
        try {
            before.keySet().forEach(p -> level.setBlockAndUpdate(p, Blocks.AIR.defaultBlockState()));
            level.setBlockAndUpdate(origin, Blocks.DIRT.defaultBlockState());
            level.setBlockAndUpdate(origin.east(), Blocks.COARSE_DIRT.defaultBlockState());
            level.setBlockAndUpdate(origin.west(), Blocks.WATER.defaultBlockState());
            run.accept("//pos1 " + origin.getX() + "," + origin.getY() + "," + origin.getZ());
            run.accept("//green 1 1");
            check(test, origin, Blocks.GRASS_BLOCK);
            check(test, origin.east(), Blocks.COARSE_DIRT);
            run.accept("/green -f 1 1");
            check(test, origin.east(), Blocks.GRASS_BLOCK);
            run.accept("//undo 2");
            check(test, origin, Blocks.DIRT);
            check(test, origin.east(), Blocks.COARSE_DIRT);

            run.accept("//snow 1 1");
            check(test, origin.above(), Blocks.SNOW);
            check(test, origin.east().above(), Blocks.SNOW);
            check(test, origin.west(), Blocks.ICE);
            run.accept("/snow -s 1 1");
            var layers = net.minecraft.world.level.block.SnowLayerBlock.LAYERS;
            test.assertTrue(level.getBlockState(origin.above()).getValue(layers) == 2,
                "snow did not accumulate");
            run.accept("/thaw 1 1");
            check(test, origin.above(), Blocks.AIR);
            check(test, origin.west(), Blocks.WATER);
            run.accept("//undo");
            check(test, origin.west(), Blocks.ICE);
            test.assertTrue(level.getBlockState(origin.above()).getValue(layers) == 2,
                "undo did not restore the snow layer count");
            run.accept("//undo 2");
            check(test, origin.above(), Blocks.AIR);
            check(test, origin.west(), Blocks.WATER);
        } finally {
            before.forEach((p, state) -> level.setBlockAndUpdate(p, state));
        }
    }

    private static void sideEffects(GameTestHelper test, Consumer<String> run, BlockPos power) {
        var level = test.getLevel();
        var lamp = power.east();
        var oldPower = level.getBlockState(power);
        var oldLamp = level.getBlockState(lamp);
        var lit = net.minecraft.world.level.block.state.properties.BlockStateProperties.LIT;
        var position = power.getX() + "," + power.getY() + "," + power.getZ();
        run.accept("//pos1 " + position);
        run.accept("//pos2 " + position);
        try {
            for (String setting : new String[] {"//perf neighbors on", "//perf neighbors off",
                    "//perf -h neighbors on", "//perf -h neighbors on", "//perf off"}) {
                level.setBlockAndUpdate(power, Blocks.AIR.defaultBlockState());
                level.setBlockAndUpdate(lamp, Blocks.REDSTONE_LAMP.defaultBlockState());
                run.accept(setting);
                boolean expected = setting.endsWith("neighbors on");
                run.accept("//set redstone_block");
                check(test, power, Blocks.REDSTONE_BLOCK);
                test.assertTrue(level.getBlockState(lamp).getValue(lit) == expected, setting);
                run.accept("//undo");
                check(test, power, Blocks.AIR);
                // The redstone lamp has a delayed off tick. Reset its state to
                // observe the notification made by redo independently.
                level.setBlockAndUpdate(lamp, Blocks.REDSTONE_LAMP.defaultBlockState());
                run.accept("//redo");
                check(test, power, Blocks.REDSTONE_BLOCK);
                test.assertTrue(level.getBlockState(lamp).getValue(lit) == expected, setting + " redo");
                run.accept("//undo");
                check(test, power, Blocks.AIR);
            }
        } finally {
            level.setBlockAndUpdate(power, oldPower);
            level.setBlockAndUpdate(lamp, oldLamp);
            run.accept("//perf on");
            run.accept("//perf validation off");
            run.accept("//perf entity_ai off");
        }
    }

    private static void deformation(GameTestHelper test, Consumer<String> run, BlockPos first) {
        var level = test.getLevel();
        var second = first.east();
        var original = level.getBlockState(second);
        try {
            level.setBlockAndUpdate(second, Blocks.STONE.defaultBlockState());
            checkChest(test, first);
            run.accept("//pos1 " + first.getX() + "," + first.getY() + "," + first.getZ());
            run.accept("//pos2 " + second.getX() + "," + second.getY() + "," + second.getZ());
            run.accept("//copy");
            // Phase is absolute. Select the opposite column regardless of spawn.
            int offset = Math.floorMod(first.getX() + 1, 2);
            run.accept("//set #copy@[" + offset + ",0,0]");
            check(test, first, Blocks.STONE);
            checkChest(test, second);
            run.accept("//undo");
            checkChest(test, first);
            check(test, second, Blocks.STONE);
            run.accept("//deform x=-x");
            check(test, first, Blocks.STONE);
            checkChest(test, second);
            run.accept("//undo");
            checkChest(test, first);
            check(test, second, Blocks.STONE);
            run.accept("//set glass");
            run.accept("//deform -l x=-x");
            check(test, first, Blocks.STONE);
            checkChest(test, second);
            run.accept("//undo");
            check(test, first, Blocks.GLASS);
            check(test, second, Blocks.GLASS);
            run.accept("//undo");
            checkChest(test, first);
            run.accept("/clearclipboard");
        } finally {
            level.setBlockAndUpdate(second, original);
        }
    }

    private static void checkPlacement(byte[] plan, BlockPos at, Block expected, int minimum) throws Exception {
        if (plan == null || plan.length < 5 || plan[0] != 1) throw new AssertionError("Placement failed for " + expected);
        var rows = java.nio.ByteBuffer.wrap(plan);
        int count = rows.getInt(1);
        rows.position(5);
        if (count < minimum || count > 65_536 || count > rows.remaining() / 16) {
            throw new AssertionError("Invalid placement count " + count);
        }
        int found = -1;
        for (int i = 0; i < count; i++) {
            var pos = new BlockPos(rows.getInt(), rows.getInt(), rows.getInt());
            int id = rows.getInt();
            if (id < 0 || Block.getId(Block.stateById(id)) != id) throw new AssertionError("Unknown state " + id);
            if (pos.equals(at)) found = Block.stateById(id).is(expected) ? i : -1;
        }
        if (found < 0) throw new AssertionError("Missing " + expected + " at " + at);
        if (rows.remaining() > (4 << 20)) throw new AssertionError("Oversized tag section");
        int last = -1;
        boolean chest = false;
        while (rows.hasRemaining()) {
            if (rows.remaining() < 8) throw new AssertionError("Truncated tag header");
            int index = rows.getInt();
            int size = rows.getInt();
            if (index <= last || index >= count || size <= 0 || size > (1 << 20) || size > rows.remaining()) {
                throw new AssertionError("Invalid placement tag range");
            }
            var bytes = new java.io.ByteArrayInputStream(plan, rows.position(), size);
            var tag = net.minecraft.nbt.NbtIo.read(new java.io.DataInputStream(bytes),
                net.minecraft.nbt.NbtAccounter.create(8L << 20));
            if (tag == null || bytes.available() != 0) throw new AssertionError("Invalid placement tag");
            if (index == found) chest = tag.getStringOr("id", "").equals("minecraft:chest");
            rows.position(rows.position() + size);
            last = index;
        }
        if (expected == Blocks.CHEST && !chest) throw new AssertionError("Missing captured treasure chest data");
    }

    private static void treePlacement(GameTestHelper test, Consumer<String> run, BlockPos ground) throws Exception {
        var level = test.getLevel();
        var plant = ground.above();
        var original = level.getBlockState(ground);
        level.setBlockAndUpdate(ground, Blocks.GRASS_BLOCK.defaultBlockState());
        var before = new java.util.HashMap<BlockPos, net.minecraft.world.level.block.state.BlockState>();
        for (var p : BlockPos.betweenClosed(ground.offset(-4, 0, -4), ground.offset(4, 15, 4))) {
            before.put(p.immutable(), level.getBlockState(p));
        }
        Runnable unchanged = () -> before.forEach((pos, state) -> {
            if (level.getBlockState(pos) != state) {
                throw new AssertionError("Tree placement leaked a write at " + pos);
            }
        });
        try {
            var api = Class.forName("dev.rustfabric.worldedit.FeaturePlacement");
            var generate = api.getMethod("generate", net.minecraft.server.level.ServerLevel.class,
                String.class, String.class, int.class, int.class, int.class);
            var plan = (byte[]) generate.invoke(null, level, "tree", "minecraft:oak",
                plant.getX(), plant.getY(), plant.getZ());
            checkPlacement(plan, plant, Blocks.OAK_LOG, 2);
            unchanged.run();
            dev.rustfabric.worldedit.GenerationLive.tree(test, plant, plan);
            unchanged.run();
            String position = ground.getX() + "," + ground.getY() + "," + ground.getZ();
            run.accept("//pos1 " + position);
            run.accept("//pos2 " + position);
            run.accept("//gmask glass");
            run.accept("//forest oak 100");
            unchanged.run();
            run.accept("//gmask");
            run.accept("//forest oak 100");
            check(test, plant, Blocks.OAK_LOG);
            run.accept("//undo");
            unchanged.run();
            String base = plant.getX() + "," + plant.getY() + "," + plant.getZ();
            run.accept("//pos1 " + base);
            run.accept("//pos2 " + base);
            run.accept("//feature oak");
            check(test, plant, Blocks.OAK_LOG);
            run.accept("//undo");
            unchanged.run();
        } finally {
            before.forEach((pos, state) -> level.setBlockAndUpdate(pos, state));
            level.setBlockAndUpdate(ground, original);
        }
    }

    private static void checkChest(GameTestHelper test, BlockPos at) {
        check(test, at, Blocks.CHEST);
        var chest = (Container) test.getLevel().getBlockEntity(at);
        var item = chest.getItem(0);
        if (!item.is(Items.DIAMOND) || item.getCount() != 7) {
            throw new AssertionError("Missing chest contents at " + at + ", got " + item);
        }
    }

    private static void check(GameTestHelper test, BlockPos at, Block expected) {
        var actual = test.getLevel().getBlockState(at).getBlock();
        if (actual != expected) {
            throw new AssertionError("Expected " + expected + " at " + at + ", got " + actual);
        }
    }
}
