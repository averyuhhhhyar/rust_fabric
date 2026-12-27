// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc;

import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.coremc.internal.CoreMcBlockCommandSender;
import com.sk89q.worldedit.coremc.internal.CoreMcCommandSender;
import com.sk89q.worldedit.coremc.internal.CoreMcInventory;
import com.sk89q.worldedit.coremc.internal.CoreMcPlatform;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.coremc.internal.CoreMcWorld;
import com.sk89q.worldedit.coremc.mixin.AccessorCommandSourceStack;
import com.sk89q.worldedit.coremc.mixin.CommandBlockSourceAccess;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.item.ItemTypes;
import java.util.Objects;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.phys.Vec3;

/** Conversion against the owning platform's current server registries. */
public abstract class CoreMcAdapter {
    protected CoreMcAdapter() {}
    protected abstract CoreMcPlatform getPlatform();

    public World fromNativeWorld(Level level) {
        return new CoreMcWorld(getPlatform(), (ServerLevel) level);
    }

    public ServerLevel toNativeWorld(World world) {
        if (Objects.requireNonNull(world) instanceof CoreMcWorld live) return live.getWorld();
        throw new UnsupportedOperationException("Cannot adapt from a " + world.getClass());
    }

    public Biome toNativeBiome(BiomeType type) {
        return getPlatform().serverRegistryAccess().lookupOrThrow(Registries.BIOME)
            .getOptional(Identifier.parse(type.id()))
            .orElseThrow(() -> new IllegalStateException("No biome for " + type.id()));
    }

    public BiomeType fromNativeBiome(Biome biome) {
        var key = getPlatform().serverRegistryAccess().lookupOrThrow(Registries.BIOME).getKey(biome);
        return BiomeType.REGISTRY.get(Objects.requireNonNull(key, "biome is not registered").toString());
    }

    public Vector3 adapt(Vec3 point) { return Vector3.at(point.x, point.y, point.z); }
    public BlockVector3 adapt(BlockPos point) { return BlockVector3.at(point.getX(), point.getY(), point.getZ()); }
    public Vec3 toVec3(BlockVector3 point) { return new Vec3(point.x(), point.y(), point.z()); }
    public BlockPos toBlockPos(BlockVector3 point) { return new BlockPos(point.x(), point.y(), point.z()); }

    public net.minecraft.core.Direction adapt(Direction face) {
        return switch (face) {
            case NORTH -> net.minecraft.core.Direction.NORTH;
            case EAST -> net.minecraft.core.Direction.EAST;
            case WEST -> net.minecraft.core.Direction.WEST;
            case SOUTH -> net.minecraft.core.Direction.SOUTH;
            case DOWN -> net.minecraft.core.Direction.DOWN;
            default -> net.minecraft.core.Direction.UP;
        };
    }

    public Direction adaptEnumFacing(net.minecraft.core.Direction face) {
        return face == null ? null : Direction.valueOf(face.name());
    }

    public net.minecraft.world.level.block.state.BlockState toNativeBlockState(BlockState state) {
        int id = BlockStateIdAccess.getBlockStateId(state);
        if (BlockStateIdAccess.isValidInternalId(id)) return Block.stateById(id);
        return getPlatform().getTransmogrifier().transmogToMinecraft(state);
    }

    public BlockState fromNativeBlockState(net.minecraft.world.level.block.state.BlockState state) {
        var mapped = BlockStateIdAccess.getBlockStateById(Block.getId(state));
        return mapped != null ? mapped : getPlatform().getTransmogrifier().transmogToWorldEdit(state);
    }

    public Block toNativeBlock(BlockType type) {
        return getPlatform().serverRegistryAccess().lookupOrThrow(Registries.BLOCK)
            .getValue(Identifier.parse(type.id()));
    }

    public BlockType fromNativeBlock(Block block) {
        var key = getPlatform().serverRegistryAccess().lookupOrThrow(Registries.BLOCK).getKey(block);
        return BlockTypes.get(key.toString());
    }

    public Item toNativeItem(ItemType type) {
        return getPlatform().serverRegistryAccess().lookupOrThrow(Registries.ITEM)
            .getValue(Identifier.parse(type.id()));
    }

    public ItemType fromNativeItem(Item item) {
        var key = getPlatform().serverRegistryAccess().lookupOrThrow(Registries.ITEM).getKey(item);
        return ItemTypes.get(key.toString());
    }

    public ItemStack toNativeItemStack(BaseItemStack stack) {
        return CoreMcInventory.toNativeItemStack(getPlatform(), stack);
    }

    public BaseItemStack fromNativeItemStack(ItemStack stack) {
        return CoreMcInventory.fromNativeItemStack(getPlatform(), stack);
    }

    public Player fromNativePlayer(ServerPlayer player) {
        return new CoreMcPlayer(getPlatform(), Objects.requireNonNull(player));
    }

    public Actor adaptCommandSource(CommandSourceStack source) {
        if (!source.getServer().isSameThread()) throw new IllegalStateException("Server thread required");
        if (source.isPlayer()) return fromNativePlayer(source.getPlayer());
        var platform = getPlatform();
        if (platform.getConfiguration().commandBlockSupport
                && source instanceof AccessorCommandSourceStack stack) {
            var sender = stack.getSource();
            if (sender instanceof CommandBlockSourceAccess scoped) {
                if (scoped.rf$worldedit$closed() || scoped.rf$worldedit$level() != source.getLevel()) {
                    throw new IllegalStateException("Command block source is closed or belongs to a different level");
                }
                return new CoreMcBlockCommandSender(platform, scoped.rf$worldedit$block(),
                    source.getLevel(), source.getPosition());
            }
            if (sender instanceof net.minecraft.world.level.BaseCommandBlock block) {
                return new CoreMcBlockCommandSender(platform, block, source.getLevel(), source.getPosition());
            }
        }
        return new CoreMcCommandSender(source);
    }
}
