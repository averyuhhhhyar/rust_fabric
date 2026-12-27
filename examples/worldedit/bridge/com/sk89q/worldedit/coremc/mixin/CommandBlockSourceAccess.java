// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.mixin;

import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.BaseCommandBlock;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

/** In 26.4.1 the command stack holds a scoped source, not the command block. */
@Mixin(targets = "net.minecraft.world.level.BaseCommandBlock$CloseableCommandBlockSource")
public interface CommandBlockSourceAccess {
    @Accessor("this$0") BaseCommandBlock rf$worldedit$block();
    @Accessor("level") ServerLevel rf$worldedit$level();
    @Accessor("closed") boolean rf$worldedit$closed();
}
