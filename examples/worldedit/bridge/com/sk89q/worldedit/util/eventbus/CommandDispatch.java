// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.eventbus;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.CommandEvent;
import com.sk89q.worldedit.fabric.FabricAdapter;
import net.minecraft.commands.CommandSourceStack;

/** Internal bridge. A JNI local reference retains this invocation's route only until Rust returns. */
public final class CommandDispatch {
    private final CommandEvent event;
    private final EventHandler[] handlers;
    private final int boundary;

    public static CommandDispatch begin(CommandSourceStack source, String input) {
        var handlers = WorldEdit.getInstance().getEventBus().snapshot().matching(CommandEvent.class);
        if (handlers.length == 0) return null;
        var actor = FabricAdapter.get().adaptCommandSource(source);
        return new CommandDispatch(new CommandEvent(actor, "/" + input), handlers);
    }

    CommandDispatch(CommandEvent event, EventHandler[] handlers) {
        this.event = event;
        this.handlers = handlers;
        // WorldEdit handles commands at NORMAL, even if an earlier listener
        // has marked the event cancelled. Freeze the split before callbacks.
        int index = 0;
        while (index < handlers.length && handlers[index].getPriority().compareTo(EventHandler.Priority.NORMAL) < 0) {
            index++;
        }
        boundary = index;
        for (int i = 0; i < boundary; i++) EventBus.dispatch(handlers[i], event);
    }

    public static void finish(CommandDispatch invocation, boolean handled) {
        if (handled) invocation.event.setCancelled(true);
        for (int i = invocation.boundary; i < invocation.handlers.length; i++) {
            EventBus.dispatch(invocation.handlers[i], invocation.event);
        }
    }
}
