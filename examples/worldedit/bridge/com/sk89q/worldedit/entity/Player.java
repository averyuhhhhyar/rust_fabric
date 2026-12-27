// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.entity;

import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Locatable;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.world.World;

/** A location-bearing actor for placement queries. */
public interface Player extends Actor, Locatable {
    World getWorld();
    BaseItemStack getItemInHand(HandSide hand);
}
