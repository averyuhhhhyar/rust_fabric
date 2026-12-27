// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.google.common.collect.Sets;
import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.blocks.BaseItem;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.mask.AbstractExtentMask;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.internal.Constants;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.TreeGenerator;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.AbstractWorld;
import com.sk89q.worldedit.world.RegenOptions;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.generation.ConfiguredFeatureType;
import com.sk89q.worldedit.world.generation.StructureType;
import com.sk89q.worldedit.world.generation.TreeType;
import com.sk89q.worldedit.world.generation.WorldEditTreeGeneration;
import com.sk89q.worldedit.world.item.ItemTypes;
import com.sk89q.worldedit.world.weather.WeatherType;
import com.sk89q.worldedit.world.weather.WeatherTypes;
import dev.rustfabric.worldedit.ClipboardEntities;
import dev.rustfabric.worldedit.FeaturePlacement;
import dev.rustfabric.worldedit.generation.TerrainReplay;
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
import net.minecraft.data.worldgen.placement.EndPlacements;
import net.minecraft.data.worldgen.placement.TreePlacements;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.Clearable;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.context.UseOnContext;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.block.LiquidBlock;
import net.minecraft.world.level.chunk.ChunkAccess;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.chunk.PalettedContainer;
import net.minecraft.world.level.chunk.status.ChunkStatus;
import net.minecraft.world.level.dimension.DimensionType;
import net.minecraft.world.level.storage.LevelResource;
import net.minecraft.world.level.storage.ServerLevelData;
import net.minecraft.world.level.storage.TagValueOutput;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.BlockHitResult;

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

    @Override
    public Mask createLiquidMask() {
        return new AbstractExtentMask(this) {
            @Override public boolean test(BlockVector3 point) {
                getWorld(); // Also check ownership if the mask was rebound to another extent.
                var state = getExtent().getBlock(point);
                return platform.getAdapter().toNativeBlockState(state).getBlock() instanceof LiquidBlock;
            }
        };
    }

    private WeakReference<CoreMcFakePlayer> itemUser;

    @Override
    public boolean useItem(BlockVector3 position, BaseItem item, Direction face) {
        var level = getWorld();
        var adapter = platform.getAdapter();
        var stack = adapter.toNativeItemStack(new BaseItemStack(item.getType(), item.getNbtReference(), 1));
        var user = itemUser == null ? null : itemUser.get();
        if (user == null) user = new CoreMcFakePlayer(level);
        // A nested use from an item callback needs a different player.
        itemUser = null;
        var hand = InteractionHand.MAIN_HAND;
        user.setItemInHand(hand, stack);
        var vector = face.toVector();
        user.absSnapTo(position.x(), position.y(), position.z(), (float) vector.toYaw(), (float) vector.toPitch());
        var pos = adapter.toBlockPos(position);
        var hit = new BlockHitResult(adapter.toVec3(position), adapter.adapt(face), pos, false);
        boolean consumed = stack.useOn(new UseOnContext(user, hand, hit)).consumesAction()
            || level.getBlockState(pos).useItemOn(stack, level, user, hand, hit).consumesAction()
            || stack.getItem().use(level, user, hand).consumesAction();
        user.setItemInHand(hand, ItemStack.EMPTY);
        itemUser = new WeakReference<>(user);
        return consumed;
    }

    @Override
    public void dropItem(Vector3 position, BaseItemStack item) {
        var level = getWorld();
        Objects.requireNonNull(position);
        if (item.getType() == ItemTypes.AIR) return;
        var stack = platform.getAdapter().toNativeItemStack(item);
        var entity = new ItemEntity(level, position.x(), position.y(), position.z(), stack);
        entity.setPickUpDelay(10);
        level.addFreshEntity(entity);
    }

    @Override
    public void simulateBlockMine(BlockVector3 position) {
        getWorld().destroyBlock(platform.getAdapter().toBlockPos(position), true);
    }

    @Override
    public boolean canPlaceAt(BlockVector3 point, BlockState state) {
        var level = getWorld();
        var adapter = platform.getAdapter();
        return adapter.toNativeBlockState(state).canSurvive(level, adapter.toBlockPos(point));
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

    @Override
    public boolean regenerate(Region region, Extent extent, RegenOptions options) {
        if (options.getSeed().isPresent()) {
            throw new UnsupportedOperationException("26.1+ worldgen does not support overriding the seed for regen");
        }
        try {
            TerrainReplay.apply(getWorld(), platform.getAdapter(), region, extent, options.shouldRegenBiomes());
            return true;
        } catch (Exception cause) {
            throw new IllegalStateException("Regen failed", cause);
        }
    }

    @Override
    @SuppressWarnings("deprecation")
    public boolean generateTree(TreeGenerator.TreeType type, EditSession session, BlockVector3 position)
            throws MaxChangedBlocksException {
        ServerLevel level = getWorld();
        var selected = type;
        if (selected == TreeGenerator.TreeType.RANDOM) {
            int index = java.util.concurrent.ThreadLocalRandom.current().nextInt(selected.ordinal());
            selected = TreeGenerator.TreeType.values()[index];
        }
        // The legacy API addresses a placed feature directly. Some supported
        // plants (chorus and fungi) are intentionally absent from the tree registry.
        var placement = switch (selected) {
            case TREE, SWAMP -> TreePlacements.OAK_CHECKED;
            case BIG_TREE -> TreePlacements.FANCY_OAK_CHECKED;
            case REDWOOD -> TreePlacements.SPRUCE_CHECKED;
            case TALL_REDWOOD -> TreePlacements.MEGA_SPRUCE_CHECKED;
            case MEGA_REDWOOD -> TreePlacements.MEGA_PINE_CHECKED;
            case BIRCH -> TreePlacements.BIRCH_CHECKED;
            case TALL_BIRCH -> TreePlacements.SUPER_BIRCH_BEES_0002;
            case JUNGLE -> TreePlacements.MEGA_JUNGLE_TREE_CHECKED;
            case SMALL_JUNGLE, SHORT_JUNGLE -> TreePlacements.JUNGLE_TREE_CHECKED;
            case JUNGLE_BUSH -> TreePlacements.JUNGLE_BUSH;
            case ACACIA -> TreePlacements.ACACIA_CHECKED;
            case DARK_OAK -> TreePlacements.DARK_OAK_CHECKED;
            case WARPED_FUNGUS -> TreePlacements.WARPED_FUNGI;
            case CRIMSON_FUNGUS -> TreePlacements.CRIMSON_FUNGI;
            case CHORUS_PLANT -> EndPlacements.CHORUS_PLANT;
            case MANGROVE -> TreePlacements.MANGROVE_CHECKED;
            case TALL_MANGROVE -> TreePlacements.TALL_MANGROVE_CHECKED;
            case CHERRY -> TreePlacements.CHERRY_CHECKED;
            case PALE_OAK -> TreePlacements.PALE_OAK_CHECKED;
            case PALE_OAK_CREAKING -> TreePlacements.PALE_OAK_CREAKING_CHECKED;
            default -> null;
        };
        if (placement == null) return false;
        if (type == TreeGenerator.TreeType.CHORUS_PLANT) position = position.add(0, 1, 0);
        return FeaturePlacement.place(level, platform.getAdapter(), session, position,
            "placed", placement.identifier().toString());
    }

    @Override
    public boolean generateTree(TreeType type, EditSession session, BlockVector3 position)
            throws MaxChangedBlocksException {
        ServerLevel level = getWorld();
        Boolean custom = WorldEditTreeGeneration.handleWorldEditTrees(this, type, session, position);
        if (custom != null) return custom;
        return FeaturePlacement.place(level, platform.getAdapter(), session, position, "tree", type.id());
    }

    @Override
    public boolean generateFeature(ConfiguredFeatureType type, EditSession session, BlockVector3 position) {
        return generate("feature", type.id(), session, position);
    }

    @Override
    public boolean generateStructure(StructureType type, EditSession session, BlockVector3 position) {
        return generate("structure", type.id(), session, position);
    }

    private boolean generate(String kind, String id, EditSession session, BlockVector3 position) {
        try {
            return FeaturePlacement.place(getWorld(), platform.getAdapter(), session, position, kind, id);
        } catch (MaxChangedBlocksException limit) {
            throw new RuntimeException(limit);
        }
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
        var entity = ClipboardEntities.create(level, type.get(), tag, location.getX(), location.getY(),
            location.getZ(), location.getYaw(), location.getPitch());
        return entity == null ? null : new CoreMcEntity(platform, entity);
    }

    static void removeIdentity(CompoundTag tag) {
        for (String key : Constants.NO_COPY_ENTITY_NBT_FIELDS) tag.remove(key);
        tag.getList("Passengers").ifPresent(children -> {
            for (int i = 0; i < children.size(); i++) removeIdentity(children.getCompoundOrEmpty(i));
        });
    }

    @Override
    public void checkLoadedChunk(BlockVector3 position) {
        getWorld().getChunk(platform.getAdapter().toBlockPos(position));
    }

    @Override
    public void fixAfterFastMode(Iterable<BlockVector2> chunks) { fixLighting(chunks); }

    @Override
    public void sendBiomeUpdates(Iterable<BlockVector2> chunks) {
        var level = getWorld();
        var loaded = new ArrayList<ChunkAccess>();
        for (var chunk : chunks) {
            loaded.add(level.getChunk(chunk.x(), chunk.z(), ChunkStatus.BIOMES, false));
        }
        level.getChunkSource().chunkMap.resendBiomesForChunks(loaded);
    }

    @Override
    public void fixLighting(Iterable<BlockVector2> chunks) {
        var level = getWorld();
        var light = level.getChunkSource().getLightEngine();
        for (var chunk : chunks) {
            var target = level.getChunk(chunk.x(), chunk.z(), ChunkStatus.INITIALIZE_LIGHT);
            light.lightChunk(target, false).exceptionally(error -> {
                System.getLogger(CoreMcWorld.class.getName()).log(System.Logger.Level.WARNING,
                    "Failed to relight chunk at " + chunk, error);
                return null;
            });
        }
    }

    @Override
    public WeatherType getWeather() {
        var data = getWorld().getServer().getWeatherData();
        if (data.isThundering()) return WeatherTypes.THUNDER_STORM;
        return data.isRaining() ? WeatherTypes.RAIN : WeatherTypes.CLEAR;
    }

    @Override
    public long getRemainingWeatherDuration() {
        var data = getWorld().getServer().getWeatherData();
        if (data.isThundering()) return data.getThunderTime();
        return data.isRaining() ? data.getRainTime() : data.getClearWeatherTime();
    }

    @Override
    public void setWeather(WeatherType type) { setWeather(type, 0); }

    @Override
    public void setWeather(WeatherType type, long duration) {
        var data = getWorld().getServer().getWeatherData();
        if (type == WeatherTypes.CLEAR) {
            data.setRaining(false);
            data.setThundering(false);
            data.setClearWeatherTime((int) duration);
        } else if (type == WeatherTypes.RAIN) {
            data.setClearWeatherTime(0);
            data.setRaining(true);
            data.setRainTime((int) duration);
        } else if (type == WeatherTypes.THUNDER_STORM) {
            data.setClearWeatherTime(0);
            data.setThundering(true);
            data.setThunderTime((int) duration);
        }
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
