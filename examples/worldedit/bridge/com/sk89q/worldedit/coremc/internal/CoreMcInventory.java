// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.mojang.serialization.Codec;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import dev.rustfabric.worldedit.NativeNbt;
import net.minecraft.core.component.DataComponentPatch;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.NbtOps;
import net.minecraft.world.item.ItemStack;

/** Decode item components with the active server's registries, including modded codecs. */
public final class CoreMcInventory {
    private static final Codec<DataComponentPatch> COMPONENTS =
        DataComponentPatch.CODEC.optionalFieldOf("components", DataComponentPatch.EMPTY).codec();

    private CoreMcInventory() {}

    public static ItemStack toNativeItemStack(CoreMcPlatform platform, BaseItemStack item) {
        var stack = new ItemStack(platform.getAdapter().toNativeItem(item.getType()), item.getAmount());
        var data = item.getNbt();
        if (data != null) {
            var ops = platform.serverRegistryAccess().createSerializationContext(NbtOps.INSTANCE);
            stack.applyComponents(COMPONENTS.parse(ops, NativeNbt.toMinecraft(data)).getOrThrow());
        }
        return stack;
    }

    public static BaseItemStack fromNativeItemStack(CoreMcPlatform platform, ItemStack stack) {
        var ops = platform.serverRegistryAccess().createSerializationContext(NbtOps.INSTANCE);
        var data = (CompoundTag) COMPONENTS.encodeStart(ops, stack.getComponentsPatch()).getOrThrow();
        // The deferred conversion owns only a serialized snapshot, never the live stack or world.
        return new BaseItemStack(platform.getAdapter().fromNativeItem(stack.getItem()),
            LazyReference.from(() -> NativeNbt.fromMinecraft(data)), stack.getCount());
    }
}
