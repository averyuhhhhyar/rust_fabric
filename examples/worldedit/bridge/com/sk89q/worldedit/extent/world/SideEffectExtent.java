// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.world;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.collection.BlockMap;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.EnumMap;
import java.util.HashSet;
import java.util.Set;

/** Write through to the world and optionally defer the side effects to commit. */
public class SideEffectExtent extends AbstractDelegateExtent {
    // SideEffectSet.none() still enables selected safety checks. Simulating
    // after placement requires every effect to be switched off during the write.
    private static final SideEffectSet DEFERRED;
    static {
        var off = new EnumMap<SideEffect, SideEffect.State>(SideEffect.class);
        for (var effect : SideEffect.values()) off.put(effect, SideEffect.State.OFF);
        DEFERRED = new SideEffectSet(off);
    }

    private final World world;
    private final BlockMap<BlockState> pending = BlockMap.create();
    private final Set<BlockVector2> dirty = new HashSet<>();
    private SideEffectSet effects = SideEffectSet.defaults();
    private boolean defer;

    public SideEffectExtent(World world) {
        super(world);
        this.world = world;
    }

    public boolean isPostEditSimulationEnabled() { return defer; }
    public void setPostEditSimulationEnabled(boolean enabled) { defer = enabled; }
    public SideEffectSet getSideEffectSet() { return effects; }
    public void setSideEffectSet(SideEffectSet effects) { this.effects = effects; }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        if (defer) pending.put(p, world.getBlock(p));
        return world.setBlock(p, block, defer ? DEFERRED : effects);
    }

    @Override public boolean setBiome(BlockVector3 p, BiomeType biome) {
        dirty.add(BlockVector2.at(p.x() >> 4, p.z() >> 4));
        return world.setBiome(p, biome);
    }

    public boolean commitRequired() { return defer || !dirty.isEmpty(); }

    @Override protected Operation commitBefore() {
        if (!commitRequired()) return null;
        return new Operation() {
            @Override public Operation resume(RunContext run) throws WorldEditException {
                if (!dirty.isEmpty()) world.sendBiomeUpdates(dirty);
                if (!defer) return null;
                var entries = pending.entrySet().iterator();
                while (run.shouldContinue() && entries.hasNext()) {
                    var entry = entries.next();
                    world.applySideEffects(entry.getKey(), entry.getValue(), effects);
                    entries.remove();
                }
                return pending.isEmpty() ? null : this;
            }

            @Override public void cancel() {}
        };
    }
}
