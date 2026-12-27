// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.coremc.internal.CoreMcBlockCommandSender;
import com.sk89q.worldedit.coremc.internal.CoreMcCommandSender;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.fabric.internal.FabricWorldEdit;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import java.nio.charset.StandardCharsets;
import java.util.UUID;
import net.minecraft.commands.CommandSource;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.network.chat.Component;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.world.level.BaseCommandBlock;
import net.minecraft.world.phys.Vec3;

/** Exercise the actual scoped source without performing any command or granting authority. */
final class CommandBlockLive {
    private static final class Probe extends BaseCommandBlock {
        @Override public boolean isValid() { return true; }
        @Override public void onUpdated(ServerLevel level) {}
        @Override public CommandSourceStack createCommandSourceStack(ServerLevel level, CommandSource source) {
            return level.getServer().createCommandSourceStack(level).withSource(source)
                .withPermission(PermissionSet.NO_PERMISSIONS);
        }

        @SuppressWarnings("try") // The scoped game source declares a broad checked close exception.
        CommandSource open(ServerLevel level) { return new CloseableCommandBlockSource(level) {}; }
    }

    @SuppressWarnings("deprecation")
    static void check(GameTestHelper test) {
        var config = FabricWorldEdit.getPlatform().getConfiguration();
        var adapter = FabricAdapter.get();
        var level = test.getLevel();
        var point = test.absolutePos(new BlockPos(1, 1, 1));
        var pos = Vec3.atCenterOf(point);
        var probe = new Probe();
        probe.setCustomName(Component.literal("rf-block"));
        var source = probe.open(level);
        var stack = probe.createCommandSourceStack(level, source).withPosition(pos);
        boolean previous = config.commandBlockSupport;
        try {
            config.commandBlockSupport = false;
            test.assertTrue(adapter.adaptCommandSource(stack) instanceof CoreMcCommandSender,
                "Disabled command block became a located actor");
            config.commandBlockSupport = true;
            test.assertTrue(adapter.adaptCommandSource(stack.withSource(CommandSource.NULL))
                instanceof CoreMcCommandSender, "A plain sender gained a command block identity");
            var actor = (CoreMcBlockCommandSender) adapter.adaptCommandSource(stack);
            test.assertTrue(actor.getName().equals("rf-block") && !actor.isPlayer()
                && actor.getLocation().toVector().equals(adapter.adapt(pos))
                && actor.getExtent() == actor.getLocation().getExtent() && !actor.setLocation(actor.getLocation()),
                "Command block actor identity or location");
            var key = actor.getSessionKey();
            var expected = UUID.nameUUIDFromBytes(("CMD" + probe.getName()).getBytes(StandardCharsets.UTF_8));
            test.assertTrue(actor.getUniqueId().equals(expected) && key.getUniqueId().equals(expected)
                && key.getName().equals("rf-block") && key.isPersistent() && !key.isActive(),
                "A detached command block should not keep a session active");
            actor.printRaw("one\ntwo\n");
            test.assertTrue(probe.getLastOutput().getString().equals("two"), "Last raw output");
            actor.print(TextComponent.of("three"));
            test.assertTrue(probe.getLastOutput().getString().equals("three"), "Last rich output");
        } finally {
            config.commandBlockSupport = previous;
            try {
                ((AutoCloseable) source).close();
            } catch (Exception error) {
                throw new IllegalStateException(error);
            }
        }
        try {
            config.commandBlockSupport = true;
            try {
                adapter.adaptCommandSource(stack);
                throw new AssertionError("Closed command source was reused");
            } catch (IllegalStateException expected) {
                test.assertTrue(expected.getMessage().contains("closed"), "Unexpected source rejection");
            }
        } finally {
            config.commandBlockSupport = previous;
        }
    }
}
