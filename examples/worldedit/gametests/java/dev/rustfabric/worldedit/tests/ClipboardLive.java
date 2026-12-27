// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.EmptyClipboardException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.math.transform.AffineTransform;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.session.ClipboardHolder;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.SessionClipboards;
import java.nio.charset.StandardCharsets;
import java.util.function.Consumer;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.entity.ChestBlockEntity;

final class ClipboardLive {
    private ClipboardLive() {}

    private static void empty(LocalSession session) {
        try {
            session.getClipboard();
            throw new AssertionError("A stale clipboard was still attached");
        } catch (EmptyClipboardException expected) {
            // Same exception as a detached empty LocalSession.
        }
    }

    static void run(GameTestHelper test, Player actor, ServerPlayer player) throws Exception {
        var sessions = WorldEdit.getInstance().getSessionManager();
        var session = sessions.get(actor);
        var level = test.getLevel();
        var source = player.createCommandSourceStack();
        Consumer<String> run = text -> level.getServer().getCommands().performPrefixedCommand(source, text);
        var at = test.absolutePos(new BlockPos(2, 2, 2));
        var point = FabricAdapter.get().adapt(at);
        var coordinates = at.getX() + "," + at.getY() + "," + at.getZ();
        var before = level.getBlockState(at);
        try {
            empty(session);
            level.setBlockAndUpdate(at, Blocks.STONE.defaultBlockState());
            run.accept("//sel cuboid");
            run.accept("//pos1 " + coordinates);
            run.accept("//pos2 " + coordinates);
            run.accept("//copy");
            var copied = session.getClipboard();
            test.assertTrue(copied == session.getClipboard()
                    && copied.getClipboard().getBlock(point).getBlockType() == BlockTypes.STONE, "Command copy");
            copied.getClipboard().setOrigin(point);
            copied.getClipboard().setBlock(point, BlockTypes.DIRT.getDefaultState());
            run.accept("//rotate 90");
            test.assertTrue(!copied.getTransform().isIdentity() && session.getClipboard() == copied,
                    "Rotation lost clipboard identity");
            run.accept("//paste -o");
            test.assertTrue(level.getBlockState(at).is(Blocks.DIRT), "Mutation was hidden by stale state");
            var data = new BlockArrayClipboard(new CuboidRegion(point, point));
            data.setBlock(point, BlockTypes.GRANITE.getDefaultState());
            var holder = new ClipboardHolder(data);
            session.setClipboard(holder);
            copied.getClipboard().setBlock(point, BlockTypes.SAND.getDefaultState());
            run.accept("//paste -o");
            test.assertTrue(level.getBlockState(at).is(Blocks.GRANITE)
                    && session.getClipboard() == holder, "Detached holder changed paste");
            var unsafe = new ClipboardHolder(data);
            unsafe.setTransform(new AffineTransform().translate(2, 3, 4));
            try {
                session.setClipboard(unsafe);
                throw new AssertionError("Translation silently discarded");
            } catch (UnsupportedOperationException expected) {
                test.assertTrue(session.getClipboard() == holder, "Unsupported clipboard replaced the current one");
            }
            run.accept("/clearclipboard");
            empty(session);
            level.setBlockAndUpdate(at, Blocks.CHEST.defaultBlockState());
            var chest = (ChestBlockEntity) level.getBlockEntity(at);
            chest.setItem(4, new ItemStack(Items.DIAMOND, 3));
            run.accept("//copy -b");
            var tagged = session.getClipboard();
            var contents = tagged.getClipboard();
            test.assertTrue(contents.hasBiomes() && contents.getBiome(point) != null
                    && contents.getFullBlock(point).getNbt() != null, "Lost sparse metadata");
            var id = player.getUUID().toString().getBytes(StandardCharsets.UTF_8);
            int[] header = new int[13];
            long version = SessionClipboards.describe(id, header, new double[12]);
            test.assertTrue(version > 0 && header[9] == 1 && header[10] > 0 && header[11] > 8, "Transfer lengths");
            int[] cells = {-1, -1};
            int shortCount = SessionClipboards.download(id, version, cells,
                    new byte[header[10]], new byte[header[11] - 1]);
            test.assertTrue(shortCount == -2 && cells[0] == -1 && cells[1] == -1, "Partial clipboard write");
            chest.clearContent();
            level.setBlockAndUpdate(at, Blocks.STONE.defaultBlockState());
            contents.setOrigin(point);
            session.setClipboard(tagged);
            run.accept("//paste -o");
            var restored = (ChestBlockEntity) level.getBlockEntity(at);
            test.assertTrue(restored != null && restored.getItem(4).is(Items.DIAMOND)
                    && restored.getItem(4).getCount() == 3, "Block entity was not preserved");
            restored.clearContent();
            level.setBlockAndUpdate(at, Blocks.AIR.defaultBlockState());
            ClipboardEntityLive.run(test, session, point, run, id);
            sessions.remove(actor);
            empty(sessions.get(actor));
        } finally {
            if (level.getBlockEntity(at) instanceof ChestBlockEntity chest) chest.clearContent();
            sessions.remove(actor);
            level.setBlockAndUpdate(at, before);
        }
        System.out.println("RF_CLIPBOARD_CELLS biome and chest data through API and command paste OK");
        System.out.println("RF_CLIPBOARD session copy, mutation, rotation, replacement, clear and retirement OK");
    }
}
