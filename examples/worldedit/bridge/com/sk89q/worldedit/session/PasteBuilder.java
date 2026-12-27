// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.extent.clipboard.Clipboard;
import com.sk89q.worldedit.extent.transform.BlockTransformExtent;
import com.sk89q.worldedit.function.mask.BlockTypeMask;
import com.sk89q.worldedit.function.mask.ExistingBlockMask;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.MaskIntersection;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.function.operation.ForwardExtentCopy;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.world.block.BlockTypes;
import java.util.Objects;

/** Capture orientation and copied region when the caller starts building a paste. */
public class PasteBuilder {
    private final Clipboard source;
    private final Transform transform;
    private final Extent target;
    private Region region;
    private BlockVector3 destination = BlockVector3.ZERO;
    private Mask mask = Masks.alwaysTrue();
    private boolean skipAir;
    private boolean skipVoid;
    private boolean entities = true;
    private boolean biomes;

    PasteBuilder(ClipboardHolder holder, Extent extent) {
        target = Objects.requireNonNull(extent);
        source = holder.getClipboard();
        transform = holder.getTransform();
        region = source.getRegion();
    }

    public PasteBuilder to(BlockVector3 point) { destination = point; return this; }
    public PasteBuilder copyRegion(Region value) { region = value; return this; }
    public PasteBuilder ignoreAirBlocks(boolean value) { skipAir = value; return this; }
    public PasteBuilder ignoreStructureVoidBlocks(boolean value) { skipVoid = value; return this; }
    public PasteBuilder copyEntities(boolean value) { entities = value; return this; }
    public PasteBuilder copyBiomes(boolean value) { biomes = value; return this; }
    public PasteBuilder maskSource(Mask value) {
        mask = value == null ? Masks.alwaysTrue() : value;
        return this;
    }

    private static Mask both(Mask first, Mask second) {
        return first == Masks.alwaysTrue() ? second : new MaskIntersection(first, second);
    }

    public Operation build() {
        var view = new BlockTransformExtent(source, transform);
        var copy = new ForwardExtentCopy(view, region, source.getOrigin(), target, destination);
        copy.setTransform(transform);
        Mask active = mask;
        if (skipAir) active = both(active, new ExistingBlockMask(source));
        if (skipVoid) active = both(active, Masks.negate(new BlockTypeMask(source, BlockTypes.STRUCTURE_VOID)));
        copy.setSourceMask(active);
        copy.setCopyingEntities(entities);
        copy.setCopyingBiomes(biomes && source.hasBiomes());
        return copy;
    }
}
