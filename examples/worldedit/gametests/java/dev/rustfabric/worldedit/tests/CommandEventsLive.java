// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.event.platform.CommandEvent;
import com.sk89q.worldedit.util.eventbus.EventHandler.Priority;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;
import net.minecraft.commands.ParseContext;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.permissions.PermissionSet;

final class CommandEventsLive {
    static void observe(GameTestHelper test, ServerPlayer player, Consumer<String> run, String raw, boolean mark)
            throws Exception {
        var bus = WorldEdit.getInstance().getEventBus();
        var events = new ArrayList<CommandEvent>();
        var states = new ArrayList<Boolean>();
        var after = new Object() {
            @Subscribe(priority = Priority.LATE)
            public void after(CommandEvent event) {
                events.add(event);
                states.add(event.isCancelled());
            }
        };
        var before = new Object() {
            @Subscribe(priority = Priority.EARLY)
            public void before(CommandEvent event) {
                events.add(event);
                states.add(event.isCancelled());
                bus.unregister(after);
                if (mark) event.setCancelled(true);
            }
        };
        bus.register(before);
        bus.register(after);
        try {
            var source = player.createCommandSourceStack();
            var commands = source.getServer().getCommands();
            var parsed = commands.parseBox().parse(raw.substring(1), ParseContext.of(source))
                .unpack().getTopContext().copyFor(source);
            var guest = source.getServer().createCommandSourceStack(source.getLevel())
                .withPermission(PermissionSet.NO_PERMISSIONS);
            test.assertTrue(parsed.getCommand().run(parsed.copyFor(guest)) == 0 && events.isEmpty(),
                "Denied command entered the listener route");
            run.accept(raw);
        } finally {
            bus.unregister(before);
            bus.unregister(after);
        }
        test.assertTrue(states.equals(List.of(false, true)) && events.getFirst() == events.getLast(),
            "Expected one command event on both sides of execution");
        var event = events.getFirst();
        test.assertTrue(event.getActor() instanceof CoreMcPlayer actor && actor.getPlayer() == player
            && event.getArguments().equals(raw), "Command source identity and input");
    }
}
