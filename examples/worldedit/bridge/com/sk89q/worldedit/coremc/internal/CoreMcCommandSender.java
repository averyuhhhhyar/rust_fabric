// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.AbstractNonPlayerActor;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.util.formatting.text.Component;
import java.util.Locale;
import java.util.UUID;
import net.minecraft.ChatFormatting;
import net.minecraft.commands.CommandSourceStack;

/** Non-player command source. Its persistent session must not retain the command stack. */
public final class CoreMcCommandSender extends AbstractNonPlayerActor {
    private static final UUID DEFAULT_ID = UUID.fromString("a233eb4b-4cab-42cd-9fd9-7e7b9a3f74be");
    private final CommandSourceStack source;
    private final long owner = Thread.currentThread().threadId();

    public CoreMcCommandSender(CommandSourceStack source) {
        if (!source.getServer().isSameThread()) throw new IllegalStateException("Server thread required");
        if (source.isPlayer()) throw new IllegalArgumentException("Cannot wrap a player");
        this.source = source;
    }

    private CommandSourceStack sender() {
        if (Thread.currentThread().threadId() != owner) throw new IllegalStateException("Server thread required");
        return source;
    }

    public UUID getUniqueId() { return DEFAULT_ID; }
    public String getName() { return sender().getTextName(); }
    public String[] getGroups() { return new String[0]; }
    public boolean hasPermission(String permission) { return true; }
    public void checkPermission(String permission) {}
    public Locale getLocale() { return WorldEdit.getInstance().getConfiguration().defaultLocale; }

    @Deprecated public void printRaw(String message) { lines(message, null); }
    @Deprecated public void printDebug(String message) { lines(message, ChatFormatting.GRAY); }
    @Deprecated public void print(String message) { lines(message, ChatFormatting.LIGHT_PURPLE); }
    @Deprecated public void printError(String message) { lines(message, ChatFormatting.RED); }

    private void lines(String message, ChatFormatting color) {
        ActorMessages.lines(message, color, sender()::sendSystemMessage);
    }

    public void print(Component message) {
        var live = sender();
        live.sendSystemMessage(ActorMessages.render(message, getLocale(), live.holderLookups()));
    }

    public SessionKey getSessionKey() { return new ConsoleKey(getName()); }

    private record ConsoleKey(String getName) implements SessionKey {
        public UUID getUniqueId() { return DEFAULT_ID; }
        public boolean isActive() { return true; }
        public boolean isPersistent() { return true; }
    }
}
