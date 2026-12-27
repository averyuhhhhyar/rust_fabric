// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.coremc.CoreMcAdapter;
import com.sk89q.worldedit.coremc.internal.CoreMcWorld;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import dev.rustfabric.worldedit.generation.GenerationPayload;
import java.io.IOException;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.nio.ByteBuffer;
import java.util.HashMap;
import java.util.Optional;
import java.util.function.Function;
import java.util.function.Predicate;
import net.minecraft.core.BlockPos;
import net.minecraft.core.SectionPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.util.ProblemReporter;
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
import net.minecraft.world.level.storage.TagValueOutput;

/**
 * Collect Minecraft's tree and feature writes without bypassing Rust masks and
 * history. Only forward known read methods. Never expose a mutable chunk, the
 * live level or an existing block entity to a feature through this adapter.
 */
public final class FeaturePlacement implements InvocationHandler {
    private final ServerLevel level;
    private final RandomSource random = RandomSource.create();
    private final Attempts attempts = new Attempts();
    private final HashMap<BlockPos, BlockState> writes = new HashMap<>();
    private final HashMap<BlockVector3, BlockEntity> entities = new HashMap<>();

    private Function<BlockPos, BlockState> original;
    private UnsupportedOperationException readFailure;

    private FeaturePlacement(ServerLevel level, Function<BlockPos, BlockState> original) {
        this.level = level;
        this.original = original;
    }

    public static boolean tree(PlacedFeature placement) {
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

    public static byte[] generate(ServerLevel level, String kind, String key, int x, int y, int z) throws IOException {
        return generate(level, kind, Identifier.parse(key), new BlockPos(x, y, z), true, level::getBlockState);
    }

    /** A direct platform call represents one attempt, including any partial writes on failure. */
    public static boolean place(ServerLevel level, CoreMcAdapter adapter, EditSession session,
                                BlockVector3 position, String kind, String key) throws MaxChangedBlocksException {
        if (!level.getServer().isSameThread()) throw new IllegalStateException("Server thread required");
        if (!(session.getWorld() instanceof CoreMcWorld world) || world.getWorld() != level) {
            throw new IllegalArgumentException("Generation requires an edit session for this level");
        }
        Identifier id = Identifier.tryParse(key);
        var origin = adapter.toBlockPos(position);
        if (id == null || !level.isInWorldBounds(origin)) return false;
        try {
            byte[] data = generate(level, kind, id, origin, false,
                at -> adapter.toNativeBlockState(session.getBlockWithBuffer(adapter.adapt(at))));
            return replay(session, data);
        } catch (IOException malformed) {
            throw new IllegalStateException("Invalid feature placement data", malformed);
        }
    }

    /** No calls into the editing extent until all ids and sparse entity payloads check out. */
    static boolean replay(EditSession session, byte[] data) throws IOException, MaxChangedBlocksException {
        if (data.length == 1 && data[0] == 2) return false;
        if (data.length < 5) throw new IOException("Missing feature placement header");
        int count = ByteBuffer.wrap(data).getInt(1);
        if (count < 0 || count > 65_536 || count > (data.length - 5) / 16) {
            throw new IOException("Invalid feature row count");
        }
        int[] rows = new int[count * 4];
        int outcome = GenerationRows.unpack(data, rows);
        if (outcome != 0 && outcome != 1) throw new IOException("Invalid feature rows");
        var tags = new TransferTags(data, 5 + count * 16);
        var blocks = new BaseBlock[count];
        for (int i = 0; i < count; i++) {
            var state = BlockStateIdAccess.getBlockStateById(rows[4 * i + 3]);
            if (state == null) throw new IOException("Unknown generation state");
            blocks[i] = tags.block(i, state);
        }
        tags.finish();
        for (int i = 0; i < count; i++) {
            int start = 4 * i;
            var point = BlockVector3.at(rows[start], rows[start + 1], rows[start + 2]);
            var block = blocks[i];
            if (block.getNbtReference() == null) session.setBlock(point, block.toImmutableState());
            else session.setBlock(point, block);
        }
        return outcome == 1;
    }

    private static byte[] generate(ServerLevel level, String kind, Identifier id, BlockPos origin,
                                   boolean command, Function<BlockPos, BlockState> original) throws IOException {
        var capture = new FeaturePlacement(level, original);
        var view = (WorldGenLevel) Proxy.newProxyInstance(WorldGenLevel.class.getClassLoader(),
            new Class<?>[] {WorldGenLevel.class}, capture);
        var generator = level.getChunkSource().getGenerator();
        try {
            if (kind.equals("structure")) return capture.encode(capture.structure(view, id, origin));
            if (kind.equals("feature")) {
                var feature = level.registryAccess().lookupOrThrow(Registries.FEATURE).getValue(id);
                return capture.encode(feature != null && feature.place(view, generator, capture.random, origin));
            }
            var tree = level.registryAccess().lookupOrThrow(Registries.PLACED_FEATURE).getValue(id);
            // Commands select from the filtered tree registry. Both direct
            // platform overloads address the full placed-feature registry.
            if (tree == null || (command && !tree(tree))) return capture.encode(false);
            int attempts = command ? 10 : 1;
            for (int i = 0; i < attempts; ++i) {
                if (tree.place(view, generator, capture.random, origin)) {
                    return capture.encode(true);
                }
            }
            return capture.encode(false);
        } catch (UnsupportedOperationException unsupported) {
            // An extent can deliberately reject a read. Preserve the plugin's exception.
            if (unsupported == capture.readFailure) throw unsupported;
            // Some decorators require live access. Discard the isolated plan.
            return new byte[] {2};
        } finally {
            capture.original = null;
            capture.readFailure = null;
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
        if (state != null) return state;
        try {
            return original.apply(pos);
        } catch (UnsupportedOperationException failure) {
            readFailure = failure;
            throw failure;
        }
    }

    // The limit and mask wrap setBlock itself. Repeated positions, identical
    // states and the separate block-entity writes at close are all attempts.
    // Keep only the latest proposed state for reads, but never coalesce rows.
    static final class Attempts {
        private final GenerationPayload payload = new GenerationPayload(5 + 16 * 64);
        private int count;

        int append(int x, int y, int z, int state) {
            if (count >= 65_536) throw new UnsupportedOperationException("Oversized placement");
            try {
                var out = payload.rows();
                if (count == 0) {
                    out.writeBoolean(false);
                    out.writeInt(0);
                }
                out.writeInt(x);
                out.writeInt(y);
                out.writeInt(z);
                out.writeInt(state);
                return count++;
            } catch (IOException impossible) {
                throw new AssertionError("In-memory placement buffer failed", impossible);
            }
        }

        void entity(int row, CompoundTag tag) throws IOException {
            payload.entity(row, tag);
        }

        byte[] finish(boolean success) throws IOException {
            if (count == 0) return new byte[] {(byte) (success ? 1 : 0), 0, 0, 0, 0};
            var data = payload.finish();
            // Patch the header only after all writes, including tags, succeeded.
            ByteBuffer.wrap(data).put((byte) (success ? 1 : 0)).putInt(count);
            return data;
        }
    }

    private static BlockVector3 at(BlockPos pos) {
        return BlockVector3.at(pos.getX(), pos.getY(), pos.getZ());
    }

    private int record(int x, int y, int z, BlockState state) {
        int id = Block.getId(state);
        if (Block.stateById(id) != state) {
            throw new UnsupportedOperationException("Unregistered placement state");
        }
        return attempts.append(x, y, z, id);
    }

    private boolean write(BlockPos pos, BlockState state) {
        if (!level.isInWorldBounds(pos)) return false;
        boolean changed = read(pos) != state;
        record(pos.getX(), pos.getY(), pos.getZ(), state);
        pos = pos.immutable();
        writes.put(pos, state);
        if (state.hasBlockEntity() && state.getBlock() instanceof EntityBlock block) {
            var entity = block.newBlockEntity(pos, state);
            if (entity != null) {
                entities.put(at(pos), entity);
                return changed;
            }
        }
        if (!entities.isEmpty()) entities.remove(at(pos));
        return changed;
    }

    private byte[] encode(boolean success) throws IOException {
        // Mirror CoreMcServerLevelDelegateProxy.close. BlockVector3 keys give
        // the source map's order when a limit cuts through the final writes.
        for (var entry : entities.entrySet()) {
            var point = entry.getKey();
            var entity = entry.getValue();
            int row = record(point.x(), point.y(), point.z(), entity.getBlockState());
            var tag = TagValueOutput.createWithContext(ProblemReporter.DISCARDING, level.registryAccess());
            entity.saveWithId(tag);
            attempts.entity(row, tag.buildResult());
        }
        return attempts.finish(success);
    }


    @Override
    @SuppressWarnings("unchecked")
    public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
        if (original == null || !level.getServer().isSameThread()) {
            throw new IllegalStateException("Generator accessed outside its capture");
        }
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
                var entity = entities.get(at((BlockPos) args[0]));
                if (args.length == 1) yield entity;
                yield Optional.ofNullable(entity).filter(e -> e.getType() == args[1]);
            }
            case "getRandom" -> random;
            case "scheduleTick", "blockUpdated", "setCurrentlyGenerating" -> null;
            case "ensureCanWrite" -> level.isInWorldBounds((BlockPos) args[0]);
            // Explicit features run against this world on the server thread.
            // Forward the scalar snow and mushroom checks, never the light engine.
            case "getBrightness", "getRawBrightness", "getMaxY", "getMinY", "getHeight", "getHeightmapPos", "getSeed", "getBiome",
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
