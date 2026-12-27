// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.google.common.collect.Sets;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.internal.Constants;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.AbstractWorld;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import dev.rustfabric.worldedit.NativeNbt;
import java.lang.ref.WeakReference;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.Set;
import net.minecraft.core.Holder;
import net.minecraft.core.SectionPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.Clearable;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.chunk.PalettedContainer;
import net.minecraft.world.level.storage.LevelResource;
import net.minecraft.world.level.dimension.DimensionType;
import net.minecraft.world.level.storage.ServerLevelData;
import net.minecraft.world.level.storage.TagValueOutput;
import net.minecraft.world.phys.AABB;

/** The platform owns the live server. Region references must not pin a dimension. */
public final class CoreMcWorld extends AbstractWorld {
    private final CoreMcPlatform platform;
    private final WeakReference<ServerLevel> world;
    private final long owner = Thread.currentThread().threadId();

    public CoreMcWorld(CoreMcPlatform platform, ServerLevel level) {
        if (!platform.owns(level.getServer())) throw new IllegalStateException("No active server on this thread");
        this.platform = Objects.requireNonNull(platform);
        world = new WeakReference<>(level);
    }

    public ServerLevel getWorld() {
        if (Thread.currentThread().threadId() != owner) throw new IllegalStateException("Server thread required");
        var level = world.get();
        if (level == null || !platform.owns(level.getServer())) {
            throw new IllegalStateException("The reference to the world was lost");
        }
        return level;
    }

    public boolean isValid() {
        if (Thread.currentThread().threadId() != owner) return false;
        var level = world.get();
        return level != null && platform.owns(level.getServer());
    }
    public String getName() { return ((ServerLevelData) getWorld().getLevelData()).getLevelName(); }
    public String id() {
        var level = getWorld();
        var types = level.getServer().registryAccess().lookupOrThrow(Registries.DIMENSION_TYPE);
        return getName() + "_" + types.getKey(level.dimensionType());
    }

    public Path getStoragePath() {
        var level = getWorld();
        return DimensionType.getStorageFolder(level.dimension(), level.getServer().getWorldPath(LevelResource.ROOT).normalize());
    }

    public int getMinY() { return getWorld().getMinY(); }
    public int getMaxY() { return getWorld().getMaxY(); }
    public BlockVector3 getSpawnPosition() {
        return platform.getAdapter().adapt(getWorld().getLevelData().getRespawnData().pos());
    }

    public BlockState getBlock(BlockVector3 position) {
        var chunk = getWorld().getChunk(position.x() >> 4, position.z() >> 4);
        var adapter = platform.getAdapter();
        return adapter.fromNativeBlockState(chunk.getBlockState(adapter.toBlockPos(position)));
    }

    public BaseBlock getFullBlock(BlockVector3 position) {
        var level = getWorld();
        var at = platform.getAdapter().toBlockPos(position);
        var tile = ((LevelChunk) level.getChunk(at)).getBlockEntity(at, LevelChunk.EntityCreationType.CHECK);
        if (tile == null) return getBlock(position).toBaseBlock();
        var tag = CoreMcLoggingProblemReporter.with(() -> "serializing block entity at " + at, reporter -> {
            var out = TagValueOutput.createWithContext(reporter, level.registryAccess());
            tile.saveWithId(out);
            return out.buildResult();
        });
        // Defer only conversion of the detached tag, never a read from a live block entity.
        return getBlock(position).toBaseBlock(LazyReference.from(() -> NativeNbt.fromMinecraft(tag)));
    }

    public int getBlockLightLevel(BlockVector3 position) {
        return getWorld().getMaxLocalRawBrightness(platform.getAdapter().toBlockPos(position));
    }

    public boolean clearContainerBlockContents(BlockVector3 position) {
        if (getWorld().getBlockEntity(platform.getAdapter().toBlockPos(position)) instanceof Clearable container) {
            container.clearContent();
            return true;
        }
        return false;
    }

    public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 position, B block, SideEffectSet effects) {
        Objects.requireNonNull(block);
        Objects.requireNonNull(effects);
        clearContainerBlockContents(position);
        return new WorldWrites(getWorld(), platform.getAdapter(), position, effects).set(block);
    }

    public Set<SideEffect> applySideEffects(BlockVector3 position, BlockState previous, SideEffectSet effects) {
        new WorldWrites(getWorld(), platform.getAdapter(), position, effects).apply(previous);
        return Sets.intersection(platform.getSupportedSideEffects(), effects.getSideEffectsToApply());
    }

    public BiomeType getBiome(BlockVector3 position) {
        var chunk = getWorld().getChunk(position.x() >> 4, position.z() >> 4);
        var biome = chunk.getBiome(position.x(), position.y(), position.z());
        return platform.getAdapter().fromNativeBiome(biome.value());
    }

    public boolean setBiome(BlockVector3 position, BiomeType biome) {
        var level = getWorld();
        var chunk = level.getChunk(position.x() >> 4, position.z() >> 4);
        var section = chunk.getSection(chunk.getSectionIndex(position.y()));
        var data = (PalettedContainer<Holder<Biome>>) section.getBiomes();
        var key = ResourceKey.create(Registries.BIOME, Identifier.parse(biome.id()));
        var value = level.registryAccess().lookupOrThrow(Registries.BIOME).getOrThrow(key);
        data.getAndSetUnchecked(SectionPos.sectionRelative(position.x()), SectionPos.sectionRelative(position.y()),
            SectionPos.sectionRelative(position.z()), value);
        chunk.markUnsaved();
        return true;
    }

    public List<? extends Entity> getEntities(Region region) {
        var level = getWorld();
        var adapter = platform.getAdapter();
        var area = new AABB(adapter.toVec3(region.getMinimumPoint()),
            adapter.toVec3(region.getMaximumPoint().add(BlockVector3.ONE)));
        var matches = level.getEntities((net.minecraft.world.entity.Entity) null, area,
            entity -> region.contains(adapter.adapt(entity.blockPosition())));
        return matches.stream().map(entity -> new CoreMcEntity(platform, entity)).toList();
    }

    public List<? extends Entity> getEntities() {
        var result = new ArrayList<Entity>();
        for (var entity : getWorld().getAllEntities()) result.add(new CoreMcEntity(platform, entity));
        return List.copyOf(result);
    }

    public Entity createEntity(Location location, BaseEntity snapshot) {
        var level = getWorld();
        var id = snapshot.getType().id();
        var type = level.registryAccess().lookupOrThrow(Registries.ENTITY_TYPE).getOptional(Identifier.parse(id));
        if (type.isEmpty()) return null;
        var data = snapshot.getNbt();
        var tag = data == null ? new CompoundTag() : NativeNbt.toMinecraft(data);
        removeIdentity(tag);
        tag.putString("id", id);
        var entity = EntityType.loadEntityRecursive(type.get(), tag, level, EntitySpawnReason.COMMAND, loaded -> {
            loaded.absSnapTo(location.getX(), location.getY(), location.getZ(), location.getYaw(), location.getPitch());
            return loaded;
        });
        if (entity == null) return null;
        level.addFreshEntityWithPassengers(entity);
        return new CoreMcEntity(platform, entity);
    }

    static void removeIdentity(CompoundTag tag) {
        for (String key : Constants.NO_COPY_ENTITY_NBT_FIELDS) tag.remove(key);
        tag.getList("Passengers").ifPresent(children -> {
            for (int i = 0; i < children.size(); i++) removeIdentity(children.getCompoundOrEmpty(i));
        });
    }

    @Override public int hashCode() { return getWorld().hashCode(); }
    @Override public boolean equals(Object other) {
        if (other instanceof CoreMcWorld live) {
            var level = live.world.get();
            return level != null && level.equals(world.get());
        }
        return other instanceof World realm && realm.getName().equals(getName());
    }
}
