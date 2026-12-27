// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.mojang.authlib.GameProfile;
import java.nio.charset.StandardCharsets;
import java.util.UUID;
import net.minecraft.server.level.ClientInformation;
import net.minecraft.server.level.ParticleStatus;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.stats.Stat;
import net.minecraft.world.entity.HumanoidArm;
import net.minecraft.world.entity.player.ChatVisiblity;

/** WorldEdit's item-use actor is a server entity without a login, ticks or statistics. */
public final class CoreMcFakePlayer extends ServerPlayer {
    private static final GameProfile PROFILE = new GameProfile(
        UUID.nameUUIDFromBytes("worldedit".getBytes(StandardCharsets.UTF_8)), "[WorldEdit]");
    private static final ClientInformation SETTINGS = new ClientInformation(
        "en_US", 16, ChatVisiblity.FULL, true, 0, HumanoidArm.LEFT, false, false, ParticleStatus.MINIMAL);

    public CoreMcFakePlayer(ServerLevel level) {
        super(level.getServer(), level, PROFILE, SETTINGS);
    }

    @Override public void tick() {}
    @Override public void awardStat(Stat<?> stat, int count) {}
    @Override public void awardStat(Stat<?> stat) {}
}
