// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.buffer;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.function.pattern.BiomePattern;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.AbstractFlatRegion;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.biome.BiomeTypes;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockTypes;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;
import java.util.stream.Collectors;

/** Masked writes stay in encounter order for a later pass. Reads still reach the original extent. */
public class ForgetfulExtentBuffer extends AbstractDelegateExtent implements Pattern, BiomePattern {
    private final Map<BlockVector3, BaseBlock> blocks = new LinkedHashMap<>();
    private final Map<BlockVector3, BiomeType> biomes = new LinkedHashMap<>();
    private final Mask mask;
    private BlockVector3 min;
    private BlockVector3 max;

    public ForgetfulExtentBuffer(Extent extent) { this(extent, Masks.alwaysTrue()); }

    public ForgetfulExtentBuffer(Extent extent, Mask mask) {
        super(extent);
        this.mask = Objects.requireNonNull(mask);
    }

    private boolean buffered(BlockVector3 point) {
        // Bounds include forwarded writes, even if the delegate later fails.
        min = min == null ? point : min.getMinimum(point);
        max = max == null ? point : max.getMaximum(point);
        return mask.test(point);
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 point, B block)
            throws WorldEditException {
        if (!buffered(point)) return getExtent().setBlock(point, block);
        blocks.put(point, block.toBaseBlock());
        return true;
    }

    @Override public boolean setBiome(BlockVector3 point, BiomeType biome) {
        if (!buffered(point)) return getExtent().setBiome(point, biome);
        biomes.put(point, biome);
        return true;
    }

    @Override public BaseBlock applyBlock(BlockVector3 point) {
        var value = blocks.get(point);
        return value != null ? value : BlockTypes.AIR.getDefaultState().toBaseBlock();
    }

    @Override public BiomeType applyBiome(BlockVector3 point) {
        var value = biomes.get(point);
        return value != null ? value : BiomeTypes.OCEAN;
    }

    public Region asRegion() {
        // ForwardExtentCopy fills the buffer after the caller constructs the region.
        return new AbstractFlatRegion(null) {
            @Override public BlockVector3 getMinimumPoint() { return min == null ? BlockVector3.ZERO : min; }
            @Override public BlockVector3 getMaximumPoint() { return max == null ? BlockVector3.ZERO : max; }
            @Override public void expand(BlockVector3... changes) {
                throw new UnsupportedOperationException("Cannot change the size of this region");
            }
            @Override public void contract(BlockVector3... changes) {
                throw new UnsupportedOperationException("Cannot change the size of this region");
            }

            @Override public boolean contains(BlockVector3 point) { return blocks.containsKey(point); }
            @Override public Iterator<BlockVector3> iterator() { return blocks.keySet().iterator(); }
            @Override public Iterable<BlockVector2> asFlatRegion() {
                return biomes.keySet().stream().map(BlockVector3::toBlockVector2).collect(Collectors.toSet());
            }
        };
    }
}
