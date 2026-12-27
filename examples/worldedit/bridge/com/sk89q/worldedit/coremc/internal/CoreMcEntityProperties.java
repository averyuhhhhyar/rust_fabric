// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.entity.metadata.EntityProperties;
import java.util.Objects;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.ExperienceOrb;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.TamableAnimal;
import net.minecraft.world.entity.ambient.AmbientCreature;
import net.minecraft.world.entity.animal.Animal;
import net.minecraft.world.entity.animal.fish.WaterAnimal;
import net.minecraft.world.entity.animal.golem.AbstractGolem;
import net.minecraft.world.entity.boss.enderdragon.EnderDragonPart;
import net.minecraft.world.entity.decoration.ArmorStand;
import net.minecraft.world.entity.decoration.ItemFrame;
import net.minecraft.world.entity.decoration.painting.Painting;
import net.minecraft.world.entity.item.FallingBlockEntity;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.PrimedTnt;
import net.minecraft.world.entity.npc.Npc;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.Projectile;
import net.minecraft.world.entity.vehicle.boat.Boat;
import net.minecraft.world.entity.vehicle.minecart.AbstractMinecart;
import net.minecraft.world.item.trading.Merchant;

/** Live Minecraft type checks. Taming and name changes must be visible through an existing facet. */
public final class CoreMcEntityProperties implements EntityProperties {
    private final Entity entity;

    public CoreMcEntityProperties(Entity entity) {
        this.entity = Objects.requireNonNull(entity);
    }

    @Override public boolean isPlayerDerived() { return entity instanceof Player; }
    @Override public boolean isProjectile() { return entity instanceof Projectile; }
    @Override public boolean isItem() { return entity instanceof ItemEntity; }
    @Override public boolean isFallingBlock() { return entity instanceof FallingBlockEntity; }
    @Override public boolean isPainting() { return entity instanceof Painting; }
    @Override public boolean isItemFrame() { return entity instanceof ItemFrame; }
    @Override public boolean isBoat() { return entity instanceof Boat; }
    @Override public boolean isMinecart() { return entity instanceof AbstractMinecart; }
    @Override public boolean isTNT() { return entity instanceof PrimedTnt; }
    @Override public boolean isExperienceOrb() { return entity instanceof ExperienceOrb; }
    @Override public boolean isLiving() { return entity instanceof Mob; }
    @Override public boolean isAnimal() { return entity instanceof Animal; }
    @Override public boolean isAmbient() { return entity instanceof AmbientCreature; }
    @Override public boolean isNPC() { return entity instanceof Npc || entity instanceof Merchant; }
    @Override public boolean isGolem() { return entity instanceof AbstractGolem; }
    @Override public boolean isTamed() { return entity instanceof TamableAnimal animal && animal.isTame(); }
    @Override public boolean isTagged() { return entity.hasCustomName(); }
    @Override public boolean isArmorStand() { return entity instanceof ArmorStand; }
    @Override public boolean isPasteable() { return !(entity instanceof ServerPlayer || entity instanceof EnderDragonPart); }
    @Override public boolean isWaterCreature() { return entity instanceof WaterAnimal; }
}
