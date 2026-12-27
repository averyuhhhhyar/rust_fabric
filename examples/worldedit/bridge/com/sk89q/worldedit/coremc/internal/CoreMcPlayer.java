// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.extension.platform.AbstractPlayerActor;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.internal.cui.CUIEvent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.CuiEvents;
import dev.rustfabric.worldedit.NativeNbt;
import java.util.Locale;
import java.util.Objects;
import java.util.Set;
import java.util.UUID;
import net.minecraft.ChatFormatting;
import net.minecraft.network.protocol.game.ClientboundBlockEntityDataPacket;
import net.minecraft.network.protocol.game.ClientboundBlockUpdatePacket;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.level.block.entity.StructureBlockEntity;

/** A server-thread view. Only the detached key crosses the session boundary. */
public class CoreMcPlayer extends AbstractPlayerActor {
    private final CoreMcPlatform platform;
    private final ServerPlayer player;
    private final long owner = Thread.currentThread().threadId();

    public CoreMcPlayer(CoreMcPlatform platform, ServerPlayer player) {
        if (!platform.owns(player.level().getServer())) throw new IllegalStateException("No active server on this thread");
        this.platform = Objects.requireNonNull(platform);
        this.player = player;
        ThreadSafeCache.getInstance().getOnlineIds().add(player.getUUID());
    }

    private static void requireServerThread(ServerPlayer player) {
        if (!player.level().getServer().isSameThread()) throw new IllegalStateException("Server thread required");
    }

    public ServerPlayer getPlayer() {
        if (Thread.currentThread().threadId() != owner) throw new IllegalStateException("Server thread required");
        if (player.hasDisconnected() || !platform.owns(player.level().getServer())) {
            throw new IllegalStateException("Player is no longer connected to this server");
        }
        return player;
    }

    public UUID getUniqueId() { return getPlayer().getUUID(); }
    public String getName() { return getPlayer().getName().getString(); }
    public World getWorld() { return platform.getAdapter().fromNativeWorld(getPlayer().level()); }
    public String[] getGroups() { return new String[0]; }
    public boolean hasPermission(String permission) {
        return platform.getPermissionsProvider().hasPermission(getPlayer(), permission);
    }

    public BaseEntity getState() {
        throw new UnsupportedOperationException("Cannot create a state from this object");
    }

    public <T> T getFacet(Class<? extends T> type) {
        // PlayerProxy forwards typed facets, preserving the original connection owner.
        return type == CoreMcPlayer.class ? type.cast(this) : null;
    }

    public BaseItemStack getItemInHand(HandSide hand) {
        var side = hand == HandSide.MAIN_HAND ? InteractionHand.MAIN_HAND : InteractionHand.OFF_HAND;
        var held = getPlayer().getItemInHand(side);
        return platform.getAdapter().fromNativeItemStack(held);
    }

    // The CoreMC platform does not supply an inventory-backed block bag.
    @Override public BlockBag getInventoryBlockBag() { return null; }

    public void giveItem(BaseItemStack item) {
        getPlayer().getInventory().add(platform.getAdapter().toNativeItemStack(item));
    }

    public Location getLocation() {
        var live = getPlayer();
        return new Location(getWorld(), live.getX(), live.getY(), live.getZ(), live.getYRot(), live.getXRot());
    }

    public boolean setLocation(Location target) {
        var live = getPlayer();
        var level = platform.getAdapter().toNativeWorld((World) target.getExtent());
        live.teleportTo(level, target.getX(), target.getY(), target.getZ(),
            Set.of(), target.getYaw(), target.getPitch(), true);
        return live.level() == level;
    }

    public boolean trySetPosition(Vector3 pos, float pitch, float yaw) {
        getPlayer().connection.teleport(pos.x(), pos.y(), pos.z(), yaw, pitch);
        return true;
    }

    public boolean isAllowedToFly() { return getPlayer().getAbilities().mayfly; }

    public void setFlying(boolean flying) {
        var live = getPlayer();
        var abilities = live.getAbilities();
        if (abilities.flying == flying) return;
        abilities.flying = flying;
        live.onUpdateAbilities();
    }

    public Locale getLocale() {
        var code = getPlayer().clientInformation().language();
        return code == null ? Locale.US : Locale.forLanguageTag(code.replace('_', '-'));
    }

    @Deprecated public void printRaw(String message) { lines(message, null); }
    @Deprecated public void printDebug(String message) { lines(message, ChatFormatting.GRAY); }
    @Deprecated public void print(String message) { lines(message, ChatFormatting.LIGHT_PURPLE); }
    @Deprecated public void printError(String message) { lines(message, ChatFormatting.RED); }

    private void lines(String message, ChatFormatting color) {
        ActorMessages.lines(message, color, getPlayer()::sendSystemMessage);
    }

    public void print(Component message) {
        var live = getPlayer();
        live.sendSystemMessage(ActorMessages.render(message, getLocale(), live.registryAccess()));
    }

    /** Packet-only selection display. A null block restores the live world state. */
    public <B extends BlockStateHolder<B>> void sendFakeBlock(BlockVector3 pos, B block) {
        var live = getPlayer();
        var at = platform.getAdapter().toBlockPos(pos);
        if (block == null) {
            live.connection.send(new ClientboundBlockUpdatePacket(live.level(), at));
            return;
        }
        var state = platform.getAdapter().toNativeBlockState(block.toImmutableState());
        live.connection.send(new ClientboundBlockUpdatePacket(at, state));
        if (block instanceof BaseBlock base && BlockTypes.STRUCTURE_BLOCK.equals(base.getBlockType())) {
            var data = base.getNbt();
            if (data == null) return;
            var display = new StructureBlockEntity(at, state);
            display.setLevel(live.level());
            var tag = NativeNbt.toMinecraft(data);
            live.connection.send(ClientboundBlockEntityDataPacket.create(display, (ignored, lookup) -> tag));
        }
    }

    @Override
    public void dispatchCUIEvent(CUIEvent event) {
        var live = getPlayer();
        var connection = live.connection;
        String type = event.getTypeId();
        if (type.isEmpty() || type.length() > 4 || type.indexOf('|') >= 0) return;
        var encoded = new StringBuilder(type);
        for (String argument : event.getParameters()) {
            if (argument.length() >= 1024 - encoded.length() || argument.indexOf('|') >= 0) return;
            encoded.append('|').append(argument);
        }
        // Event getters can call back into the server before the Rust handshake check.
        if (live.connection == connection && !live.hasDisconnected() && platform.owns(live.level().getServer())) {
            CuiEvents.send(live, encoded.toString());
        }
    }

    public SessionKey getSessionKey() { return new SessionKeyImpl(getPlayer()); }

    public static final class SessionKeyImpl implements SessionKey {
        private final UUID uuid;
        private final String name;

        public SessionKeyImpl(ServerPlayer player) {
            requireServerThread(player);
            uuid = player.getUUID();
            name = player.getName().getString();
        }

        public UUID getUniqueId() { return uuid; }
        public String getName() { return name; }
        public boolean isPersistent() { return true; }
        public boolean isActive() { return ThreadSafeCache.getInstance().getOnlineIds().contains(uuid); }
    }
}
