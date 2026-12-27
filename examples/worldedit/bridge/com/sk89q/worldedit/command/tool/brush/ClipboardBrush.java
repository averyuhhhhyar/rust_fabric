// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool.brush;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.operation.Operations;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.session.ClipboardHolder;

/** Reuse the clipboard's transform, source masking and normal paste operation. */
public class ClipboardBrush implements Brush {
    private final ClipboardHolder holder;
    private final boolean ignoreAir;
    private final boolean ignoreVoid;
    private final boolean usingOrigin;
    private final boolean entities;
    private final boolean biomes;
    private final Mask source;

    public ClipboardBrush(ClipboardHolder holder, boolean ignoreAir, boolean usingOrigin) {
        this(holder, ignoreAir, false, usingOrigin, false, false, null);
    }

    @Deprecated
    public ClipboardBrush(ClipboardHolder holder, boolean ignoreAir, boolean usingOrigin,
            boolean entities, boolean biomes, Mask source) {
        this(holder, ignoreAir, false, usingOrigin, entities, biomes, source);
    }

    public ClipboardBrush(ClipboardHolder holder, boolean ignoreAir, boolean ignoreVoid, boolean usingOrigin,
            boolean entities, boolean biomes, Mask source) {
        this.holder = holder;
        this.ignoreAir = ignoreAir;
        this.ignoreVoid = ignoreVoid;
        this.usingOrigin = usingOrigin;
        this.entities = entities;
        this.biomes = biomes;
        this.source = source;
    }

    @Override public void build(EditSession session, BlockVector3 position, Pattern material, double size)
            throws MaxChangedBlocksException {
        var clipboard = holder.getClipboard();
        var offset = clipboard.getRegion().getCenter().toBlockPoint().subtract(clipboard.getOrigin());
        var paste = holder.createPaste(session).to(usingOrigin ? position : position.subtract(offset))
            .ignoreAirBlocks(ignoreAir).ignoreStructureVoidBlocks(ignoreVoid)
            .copyEntities(entities).copyBiomes(biomes).maskSource(source).build();
        Operations.completeLegacy(paste);
    }
}
