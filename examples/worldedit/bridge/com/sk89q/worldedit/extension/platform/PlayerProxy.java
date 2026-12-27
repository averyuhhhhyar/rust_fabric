// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.internal.cui.CUIEvent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.gamemode.GameMode;
import java.util.Locale;
import java.util.Objects;
import java.util.UUID;

/** A matched editing world does not change the owner of the player's location or session. */
class PlayerProxy extends AbstractPlayerActor {
    private final Player base;
    private final Actor permissions;
    private final Actor cui;
    private final World world;

    PlayerProxy(Player base, Actor permissions, Actor cui, World world) {
        this.base = Objects.requireNonNull(base);
        this.permissions = Objects.requireNonNull(permissions);
        this.cui = Objects.requireNonNull(cui);
        this.world = Objects.requireNonNull(world);
    }

    @Override public String[] getGroups() { return permissions.getGroups(); }
    @Override public boolean hasPermission(String permission) { return permissions.hasPermission(permission); }
    @Override public void dispatchCUIEvent(CUIEvent event) { cui.dispatchCUIEvent(event); }
    @Override public World getWorld() { return world; }

    @Override public UUID getUniqueId() { return base.getUniqueId(); }
    @Override public String getName() { return base.getName(); }
    @Override public String getDisplayName() { return base.getDisplayName(); }
    @Override public Locale getLocale() { return base.getLocale(); }
    @Override public SessionKey getSessionKey() { return base.getSessionKey(); }
    @Override public <T> T getFacet(Class<? extends T> type) { return base.getFacet(type); }
    @Override public void sendAnnouncements() { base.sendAnnouncements(); }
    @Override public GameMode getGameMode() { return base.getGameMode(); }
    @Override public void setGameMode(GameMode mode) { base.setGameMode(mode); }
    @Override public BaseItemStack getItemInHand(HandSide side) { return base.getItemInHand(side); }
    @Override public void giveItem(BaseItemStack item) { base.giveItem(item); }
    @Override public BlockBag getInventoryBlockBag() { return base.getInventoryBlockBag(); }

    @Override public Location getLocation() { return base.getLocation(); }
    @Override public boolean setLocation(Location location) { return base.setLocation(location); }
    @Override public boolean trySetPosition(Vector3 position, float pitch, float yaw) {
        return base.trySetPosition(position, pitch, yaw);
    }
    @Override public void floatAt(int x, int y, int z, boolean alwaysGlass) {
        base.floatAt(x, y, z, alwaysGlass);
    }
    @Override public <B extends BlockStateHolder<B>> void sendFakeBlock(BlockVector3 position, B block) {
        base.sendFakeBlock(position, block);
    }
    @Override public BaseEntity getState() {
        throw new UnsupportedOperationException("Can't getState() on a player");
    }

    @Override public void print(Component message) { base.print(message); }
    @Override @Deprecated public void printRaw(String message) { base.print(TextComponent.of(message)); }
    @Override @Deprecated public void printDebug(String message) { base.printDebug(TextComponent.of(message)); }
    @Override @Deprecated public void print(String message) { base.printInfo(TextComponent.of(message)); }
    @Override @Deprecated public void printError(String message) { base.printError(TextComponent.of(message)); }
}
