// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.blocks.BaseItem;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.function.mask.BlockTypeMask;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.weather.WeatherType;
import com.sk89q.worldedit.world.weather.WeatherTypes;
import java.nio.file.Path;
import java.util.PriorityQueue;

public abstract class AbstractWorld implements World {
    public final <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 position, B block)
            throws WorldEditException {
        return setBlock(position, block, SideEffectSet.defaults());
    }

    public BlockVector3 getMinimumPoint() { return BlockVector3.at(-30_000_000, getMinY(), -30_000_000); }
    public BlockVector3 getMaximumPoint() { return BlockVector3.at(30_000_000, getMaxY(), 30_000_000); }
    public Path getStoragePath() { return null; }
    public Operation commit() { return null; }

    public int getMinY() { return 0; }
    public int getMaxY() { return 255; }
    public boolean isValid() { return true; }
    public boolean useItem(BlockVector3 position, BaseItem item, Direction face) { return false; }
    public Mask createLiquidMask() { return new BlockTypeMask(this, BlockTypes.LAVA, BlockTypes.WATER); }

    public void dropItem(Vector3 position, BaseItemStack item, int count) {
        for (int i = 0; i < count; i++) dropItem(position, item);
    }

    public void checkLoadedChunk(BlockVector3 position) {}
    public void sendBiomeUpdates(Iterable<BlockVector2> chunks) {}
    @SuppressWarnings("deprecation") public void fixAfterFastMode(Iterable<BlockVector2> chunks) {}
    @SuppressWarnings("deprecation") public void fixLighting(Iterable<BlockVector2> chunks) {}

    public WeatherType getWeather() { return WeatherTypes.CLEAR; }
    public long getRemainingWeatherDuration() { return 0; }
    public void setWeather(WeatherType type) {}
    public void setWeather(WeatherType type, long duration) {}

    private record Effect(Vector3 point, BlockType type, double priority) implements Comparable<Effect> {
        @Override public int compareTo(Effect other) { return Double.compare(priority, other.priority); }
    }

    // Many short-lived world wrappers never opt in to this deprecated API.
    private PriorityQueue<Effect> effects;

    @Deprecated
    public boolean playEffect(Vector3 point, int type, int data) { return false; }

    @Deprecated
    public boolean queueBlockBreakEffect(Platform server, BlockVector3 point, BlockType type, double priority) {
        if (effects == null) {
            var queue = new PriorityQueue<Effect>();
            if (server.schedule(0, 1, () -> playQueued(queue)) == -1) return false;
            effects = queue;
        }
        effects.add(new Effect(point.toVector3(), type, priority));
        return true;
    }

    @SuppressWarnings("deprecation")
    private void playQueued(PriorityQueue<Effect> queue) {
        int count = Math.clamp(queue.size() / 3, 1, 30);
        for (int i = 0; i < count; i++) {
            var effect = queue.poll();
            if (effect == null) return;
            playEffect(effect.point(), 2001, effect.type().getLegacyId());
        }
    }
}
