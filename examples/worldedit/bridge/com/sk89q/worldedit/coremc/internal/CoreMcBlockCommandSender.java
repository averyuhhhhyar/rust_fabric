// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.AbstractCommandBlockActor;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.formatting.text.Component;
import java.lang.ref.WeakReference;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import java.util.UUID;
import net.minecraft.ChatFormatting;
import net.minecraft.core.BlockPos;
import net.minecraft.core.SectionPos;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.BaseCommandBlock;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.phys.Vec3;

/** A stationary non-player actor. The session key retains neither the stack nor a live level. */
public final class CoreMcBlockCommandSender extends AbstractCommandBlockActor {
    private final BaseCommandBlock block;
    private final CoreMcPlatform platform;
    private final ServerLevel level;
    private final long owner = Thread.currentThread().threadId();
    private final UUID id;
    private final BlockPos position;

    public CoreMcBlockCommandSender(CoreMcPlatform platform, BaseCommandBlock sender, ServerLevel level, Vec3 pos) {
        super(new Location(platform.getAdapter().fromNativeWorld(level), platform.getAdapter().adapt(pos)));
        this.platform = platform;
        this.level = level;
        this.block = sender;
        // Upstream keys use the component's representation, not only its display text.
        this.id = UUID.nameUUIDFromBytes((UUID_PREFIX + sender().getName()).getBytes(StandardCharsets.UTF_8));
        this.position = BlockPos.containing(pos);
    }

    private BaseCommandBlock sender() {
        if (Thread.currentThread().threadId() != owner || !platform.owns(level.getServer())
                || level.getServer().getLevel(level.dimension()) != level) {
            throw new IllegalStateException("No active command block level on this thread");
        }
        return block;
    }

    @Override public UUID getUniqueId() { return id; }
    @Override public String getName() { return sender().getName().getString(); }
    @Override public Locale getLocale() { return WorldEdit.getInstance().getConfiguration().defaultLocale; }
    @Override public String[] getGroups() { return new String[0]; }
    // Same non-player authorization as CoreMcCommandSender. Brigadier checks the original stack first.
    @Override public boolean hasPermission(String permission) { return true; }
    @Override public void checkPermission(String permission) {}

    @Override @Deprecated public void printRaw(String text) { lines(text, null); }
    @Override @Deprecated public void printDebug(String text) { lines(text, ChatFormatting.GRAY); }
    @Override @Deprecated public void print(String text) { lines(text, ChatFormatting.LIGHT_PURPLE); }
    @Override @Deprecated public void printError(String text) { lines(text, ChatFormatting.RED); }

    private void lines(String text, ChatFormatting color) {
        ActorMessages.lines(text, color, sender()::setLastOutput);
    }

    @Override public void print(Component message) {
        sender();
        var rendered = ActorMessages.render(message, getLocale(), level.registryAccess());
        sender().setLastOutput(rendered);
    }

    @Override public SessionKey getSessionKey() {
        return new Key(id, getName(), position, level, platform);
    }

    private static final class Key implements SessionKey {
        private final UUID id;
        private final String name;
        private final BlockPos position;
        private final WeakReference<ServerLevel> level;
        private final WeakReference<CoreMcPlatform> platform;
        private final long owner = Thread.currentThread().threadId();
        private volatile boolean active = true;

        Key(UUID id, String name, BlockPos position, ServerLevel level, CoreMcPlatform platform) {
            this.id = id;
            this.name = name;
            this.position = position;
            this.level = new WeakReference<>(level);
            this.platform = new WeakReference<>(platform);
        }

        @Override public String getName() { return name; }
        @Override public UUID getUniqueId() { return id; }
        @Override public boolean isPersistent() { return true; }

        @Override public boolean isActive() {
            if (Thread.currentThread().threadId() != owner) return active;
            var world = level.get();
            var current = platform.get();
            if (world == null || current == null || !current.owns(world.getServer())
                    || world.getServer().getLevel(world.dimension()) != world
                    || !world.getChunkSource().hasChunk(SectionPos.blockToSectionCoord(position.getX()),
                        SectionPos.blockToSectionCoord(position.getZ()))) {
                active = false;
            } else {
                var type = world.getBlockState(position).getBlock();
                active = type == Blocks.COMMAND_BLOCK || type == Blocks.CHAIN_COMMAND_BLOCK
                    || type == Blocks.REPEATING_COMMAND_BLOCK;
            }
            return active;
        }
    }
}
