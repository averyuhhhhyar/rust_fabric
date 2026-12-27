// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.Optional;
import java.util.function.Predicate;
import net.minecraft.core.BlockPos;
import net.minecraft.core.SectionPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.nbt.NbtIo;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.util.RandomSource;
import net.minecraft.util.datafix.DataFixers;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.StructureManager;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.EntityBlock;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.WorldOptions;
import net.minecraft.world.level.levelgen.densityfunction.SamplerContext;
import net.minecraft.world.level.levelgen.feature.CoralTreeFeature;
import net.minecraft.world.level.levelgen.feature.FallenTreeFeature;
import net.minecraft.world.level.levelgen.feature.TreeFeature;
import net.minecraft.world.level.levelgen.placement.PlacedFeature;
import net.minecraft.world.level.levelgen.structure.BoundingBox;
import net.minecraft.world.level.levelgen.structure.StructureCheck;

/**
 * Collect Minecraft's tree and feature writes without bypassing Rust masks and
 * history. Only forward known read methods. Never expose a mutable chunk, the
 * live level or an existing block entity to a feature through this adapter.
 */
public final class FeaturePlacement implements InvocationHandler {
    private final ServerLevel level;
    private final RandomSource random = RandomSource.create();
    private final LinkedHashMap<BlockPos, BlockState> writes = new LinkedHashMap<>();
    private final HashMap<BlockPos, BlockEntity> entities = new HashMap<>();

    private FeaturePlacement(ServerLevel level) {
        this.level = level;
    }

    private static boolean tree(PlacedFeature placement) {
        var feature = placement.feature().value();
        return feature instanceof TreeFeature || feature instanceof FallenTreeFeature
            || feature instanceof CoralTreeFeature;
    }

    public static String keys(ServerLevel level, String kind) {
        if (kind.equals("feature") || kind.equals("structure")) {
            var ids = kind.equals("feature")
                ? level.registryAccess().lookupOrThrow(Registries.FEATURE).keySet()
                : level.registryAccess().lookupOrThrow(Registries.STRUCTURE).keySet();
            var keys = new StringBuilder();
            for (var key : ids) {
                keys.append(key).append('\n');
            }
            return keys.toString();
        }
        var registry = level.registryAccess().lookupOrThrow(Registries.PLACED_FEATURE);
        var keys = new StringBuilder();
        for (var key : registry.keySet()) {
            var feature = registry.getValue(key);
            if (feature != null && tree(feature)) keys.append(key).append('\n');
        }
        return keys.toString();
    }

    public static String generate(ServerLevel level, String kind, String key, int x, int y, int z) throws IOException {
        var capture = new FeaturePlacement(level);
        var view = (WorldGenLevel) Proxy.newProxyInstance(WorldGenLevel.class.getClassLoader(),
            new Class<?>[] {WorldGenLevel.class}, capture);
        var origin = new BlockPos(x, y, z);
        var id = Identifier.parse(key);
        var generator = level.getChunkSource().getGenerator();
        try {
            if (kind.equals("structure")) return capture.encode(capture.structure(view, id, origin));
            if (kind.equals("feature")) {
                var feature = level.registryAccess().lookupOrThrow(Registries.FEATURE).getValue(id);
                return capture.encode(feature != null && feature.place(view, generator, capture.random, origin));
            }
            var tree = level.registryAccess().lookupOrThrow(Registries.PLACED_FEATURE).getValue(id);
            if (tree == null || !tree(tree)) return "0\n";
            // TreeGenerator attempts up to ten placements on the same edit session.
            for (int i = 0; i < 10; ++i) {
                if (tree.place(view, generator, capture.random, origin)) {
                    return capture.encode(true);
                }
            }
            return capture.encode(false);
        } catch (UnsupportedOperationException unsupported) {
            // Some decorators require live access. Discard the isolated plan.
            return "unsupported\n";
        }
    }

    private boolean structure(WorldGenLevel view, Identifier id, BlockPos origin) {
        var registry = level.registryAccess().lookupOrThrow(Registries.STRUCTURE);
        var structure = registry.getValue(id);
        if (structure == null) return false;
        var chunks = level.getChunkSource();
        var generator = chunks.getGenerator();
        var state = chunks.randomState();
        var sampler = state.createClimateSampler(SamplerContext.builder().enableCaches().build());
        var templates = level.getStructureTemplateManager();
        long seed = level.getSeed();
        var start = structure.generate(registry.wrapAsHolder(structure), level.dimension(),
            level.registryAccess(), generator, generator.getBiomeSource(), sampler, state,
            templates, seed, ChunkPos.containing(origin), view, biome -> true);
        if (start == null) return false;

        var area = start.getBoundingBox();
        var min = new ChunkPos(SectionPos.blockToSectionCoord(area.minX()),
            SectionPos.blockToSectionCoord(area.minZ()));
        var max = new ChunkPos(SectionPos.blockToSectionCoord(area.maxX()),
            SectionPos.blockToSectionCoord(area.maxZ()));
        long width = 1L + max.x() - min.x();
        long depth = 1L + max.z() - min.z();
        if (width <= 0 || depth <= 0 || width * depth > 256) {
            throw new UnsupportedOperationException("oversized structure");
        }

        // Give post-processing its own structure index and no storage scanner.
        // Neither the live StructureManager nor the level may escape into a piece.
        var index = new StructureCheck((pos, visitor) -> {
            throw new UnsupportedOperationException("chunk storage scan");
        }, level.registryAccess(), templates, level.dimension(), generator, state,
            view, generator.getBiomeSource(), seed, DataFixers.getDataFixer());
        var manager = new StructureManager(view, new WorldOptions(seed, true, false), index);
        ChunkPos.rangeClosed(min, max).forEach(chunk -> {
            var box = new BoundingBox(chunk.getMinBlockX(), view.getMinY(), chunk.getMinBlockZ(),
                chunk.getMaxBlockX(), view.getMaxY(), chunk.getMaxBlockZ());
            start.placeInChunk(view, manager, generator, random, box, chunk);
        });
        return true;
    }

    private BlockState read(BlockPos pos) {
        var state = writes.get(pos);
        return state == null ? level.getBlockState(pos) : state;
    }

    private boolean write(BlockPos pos, BlockState state) {
        if (!level.isInWorldBounds(pos) || read(pos) == state) return false;
        if (writes.size() >= 65536) throw new UnsupportedOperationException("oversized placement");
        pos = pos.immutable();
        writes.put(pos, state);
        entities.remove(pos);
        if (state.hasBlockEntity() && state.getBlock() instanceof EntityBlock block) {
            var entity = block.newBlockEntity(pos, state);
            if (entity != null) entities.put(pos, entity);
        }
        return true;
    }

    private String encode(boolean success) throws IOException {
        var result = new StringBuilder(success ? "1\n" : "0\n");
        for (var entry : writes.entrySet()) {
            var pos = entry.getKey();
            result.append(pos.getX()).append(' ').append(pos.getY()).append(' ')
                .append(pos.getZ()).append(' ').append(Block.getId(entry.getValue()));
            var entity = entities.get(pos);
            if (entity != null) {
                var tag = entity.saveWithFullMetadata(level.registryAccess());
                tag.remove("x");
                tag.remove("y");
                tag.remove("z");
                var bytes = new ByteArrayOutputStream();
                NbtIo.write(tag, new DataOutputStream(bytes));
                result.append(' ').append(HexFormat.of().formatHex(bytes.toByteArray()));
            }
            if (result.length() > 8 * 1024 * 1024) return "unsupported\n";
            result.append('\n');
        }
        return result.toString();
    }

    @Override
    @SuppressWarnings("unchecked")
    public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
        return switch (method.getName()) {
            case "getBlockState" -> read((BlockPos) args[0]);
            case "getFluidState" -> read((BlockPos) args[0]).getFluidState();
            case "isStateAtPosition" ->
                ((Predicate<BlockState>) args[1]).test(read((BlockPos) args[0]));
            case "isFluidAtPosition" -> ((Predicate<Object>) args[1])
                .test(read((BlockPos) args[0]).getFluidState());
            case "setBlock", "setBlockAndUpdate" -> write((BlockPos) args[0], (BlockState) args[1]);
            case "removeBlock", "destroyBlock" -> write((BlockPos) args[0], Blocks.AIR.defaultBlockState());
            case "getBlockEntity" -> {
                var entity = entities.get((BlockPos) args[0]);
                if (args.length == 1) yield entity;
                yield Optional.ofNullable(entity).filter(e -> e.getType() == args[1]);
            }
            case "getRandom" -> random;
            case "scheduleTick", "blockUpdated", "setCurrentlyGenerating" -> null;
            case "ensureCanWrite" -> level.isInWorldBounds((BlockPos) args[0]);
            case "getMaxY", "getMinY", "getHeight", "getHeightmapPos", "getSeed", "getBiome",
                 "registryAccess", "isOutsideBuildHeight", "getSeaLevel", "dimensionType" -> {
                try {
                    yield method.invoke(level, args);
                } catch (InvocationTargetException failure) {
                    throw failure.getCause();
                }
            }
            default -> {
                if (method.isDefault()) yield InvocationHandler.invokeDefault(proxy, method, args);
                throw new UnsupportedOperationException(method.getName());
            }
        };
    }
}
