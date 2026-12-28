// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.command.tool.TreePlanter;
import com.sk89q.worldedit.function.generator.FeatureGenerator;
import com.sk89q.worldedit.function.generator.FloraGenerator;
import com.sk89q.worldedit.function.generator.GardenPatchGenerator;
import com.sk89q.worldedit.EditSessionBuilder;
import com.sk89q.worldedit.EditSessionFactory;
import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.command.tool.brush.Brush;
import com.sk89q.worldedit.command.tool.brush.GravityBrush;
import com.sk89q.worldedit.command.tool.brush.ClipboardBrush;
import com.sk89q.worldedit.command.tool.brush.CylinderBrush;
import com.sk89q.worldedit.command.tool.brush.HollowCylinderBrush;
import com.sk89q.worldedit.command.tool.brush.HollowSphereBrush;
import com.sk89q.worldedit.command.tool.brush.SphereBrush;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.extent.EditSessionEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.extension.platform.Watchdog;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.buffer.ForgetfulExtentBuffer;
import com.sk89q.worldedit.extent.buffer.internal.BatchingExtent;
import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.extent.reorder.ChunkBatchingExtent;
import com.sk89q.worldedit.extent.reorder.MultiStageReorder;
import com.sk89q.worldedit.extent.validation.BlockChangeLimiter;
import com.sk89q.worldedit.extent.world.SideEffectExtent;
import com.sk89q.worldedit.function.EditContext;
import com.sk89q.worldedit.function.LayerFunction;
import com.sk89q.worldedit.function.biome.BiomeReplace;
import com.sk89q.worldedit.function.block.BlockDistributionCounter;
import com.sk89q.worldedit.function.block.SnowSimulator;
import com.sk89q.worldedit.function.block.Naturalizer;
import com.sk89q.worldedit.function.factory.Snow;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.MaskIntersection;
import com.sk89q.worldedit.function.operation.Operations;
import com.sk89q.worldedit.function.operation.SetLocatedBlocks;
import com.sk89q.worldedit.function.pattern.BlockPattern;
import com.sk89q.worldedit.history.change.BlockChange;
import com.sk89q.worldedit.history.change.Change;
import com.sk89q.worldedit.history.changeset.BlockOptimizedHistory;
import com.sk89q.worldedit.util.LocatedBlock;
import com.sk89q.worldedit.util.collection.LocatedBlockList;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.function.util.RegionOffset;
import com.sk89q.worldedit.function.visitor.BreadthFirstSearch;
import com.sk89q.worldedit.function.visitor.LayerVisitor;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.regions.AbstractRegion;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.function.factory.Deform;
import com.sk89q.worldedit.regions.TransformRegion;
import com.sk89q.worldedit.regions.selector.limit.PermissiveSelectorLimits;
import com.sk89q.worldedit.regions.factory.RegionFactory;
import com.sk89q.worldedit.regions.factory.CuboidRegionFactory;
import com.sk89q.worldedit.regions.factory.CylinderRegionFactory;
import com.sk89q.worldedit.regions.factory.FixedHeightCuboidRegionFactory;
import com.sk89q.worldedit.regions.factory.FixedHeightCylinderRegionFactory;
import com.sk89q.worldedit.regions.factory.SphereRegionFactory;
import com.sk89q.worldedit.regions.EllipsoidRegion;
import com.sk89q.worldedit.regions.FlatRegion;
import com.sk89q.worldedit.regions.NullRegion;
import com.sk89q.worldedit.regions.Polygonal2DRegion;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.RegionIntersection;
import com.sk89q.worldedit.regions.RegionOperationException;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.internal.expression.Expression;
import com.sk89q.worldedit.math.transform.ScaleAndTranslateTransform;
import com.sk89q.worldedit.regions.shape.ArbitraryBiomeShape;
import com.sk89q.worldedit.regions.shape.ArbitraryShape;
import com.sk89q.worldedit.regions.shape.RegionShape;
import com.sk89q.worldedit.registry.state.BooleanProperty;
import com.sk89q.worldedit.registry.state.IntegerProperty;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.session.ClipboardHolder;
import com.sk89q.worldedit.session.request.Request;
import com.sk89q.worldedit.session.request.RequestSelection;
import com.sk89q.worldedit.util.Countable;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.TreeGenerator;
import com.sk89q.worldedit.util.eventbus.EventHandler;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import com.sk89q.worldedit.util.io.ResourceLoader;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.translation.TranslationManager;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.chunk.Chunk;
import com.sk89q.worldedit.world.generation.ConfiguredFeatureType;
import com.sk89q.worldedit.world.generation.StructureType;
import com.sk89q.worldedit.world.generation.TreeType;
import com.sk89q.worldedit.world.generation.WorldEditTreeGeneration;
import com.sk89q.worldedit.world.generation.WorldEditTreeTypes;
import com.sk89q.worldedit.world.registry.BlockMaterial;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import com.sk89q.worldedit.world.registry.PassthroughBlockMaterial;
import com.sk89q.worldedit.world.snapshot.SnapshotRepository;
import com.sk89q.worldedit.world.snapshot.experimental.Snapshot;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotInfo;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotRestore;
import com.sk89q.worldedit.world.storage.ChunkStore;
import com.sk89q.worldedit.world.storage.MissingChunkException;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.net.URI;
import java.nio.file.Path;
import java.time.ZoneId;
import java.time.ZonedDateTime;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.NoSuchElementException;
import java.util.Set;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Run the identical, stock-compiled caller with -ea against each artifact in isolation. */
public final class EditSessionChecks {
    private static final BlockVector3 A = BlockVector3.at(-17, -64, 0);
    private static final BlockVector3 B = BlockVector3.at(32, 319, 7);
    private static final List<String> trace = new ArrayList<>();

    private EditSessionChecks() {}

    private static BlockState state(String id) {
        return new BlockType("test:" + id) {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of(); }
        }.getDefaultState();
    }

    private static final class Failure extends WorldEditException {
        private static final long serialVersionUID = 1L;
    }

    private static final class Storage extends NullWorld {
        private final Map<BlockVector3, BaseBlock> values = new HashMap<>();
        private final BaseBlock initial = state("before").toBaseBlock();
        private final Failure failure = new Failure();
        private boolean fail;
        private final Map<BlockVector3, BiomeType> biomes = new HashMap<>();
        private final BiomeType fallback = new BiomeType("test:default");

        @Override public BiomeType getBiome(BlockVector3 p) { return biomes.getOrDefault(p, fallback); }
        @Override public boolean setBiome(BlockVector3 p, BiomeType biome) {
            biomes.put(p, biome);
            return true;
        }
        @Override public void sendBiomeUpdates(Iterable<BlockVector2> chunks) {
            for (var chunk : chunks) trace.add("biomes:" + chunk);
        }


        @Override public int getMinY() { return -64; }
        @Override public int getMaxY() { return 319; }
        @Override public BaseBlock getFullBlock(BlockVector3 p) { return values.getOrDefault(p, initial); }
        @Override public BlockState getBlock(BlockVector3 p) { return getFullBlock(p).toImmutableState(); }

        @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 p, T state, SideEffectSet effects)
                throws WorldEditException {
            if (fail) throw failure;
            trace.add("write:" + p.x() + ":" + state.getBlockType().id() + ":" + effects.doesApplyAny());
            values.put(p, state.toBaseBlock());
            return true;
        }

        @Override public Set<SideEffect> applySideEffects(BlockVector3 p, BlockState before, SideEffectSet effects) {
            trace.add("apply:" + p.x() + ":" + before.getBlockType().id() + ":" + effects.doesApplyAny());
            return effects.getSideEffectsToApply();
        }
    }

    public static final class Listener {
        @Subscribe(priority = EventHandler.Priority.LATE)
        public void observe(EditSessionEvent event) {
            trace.add("wrapped:" + event.getStage() + ":" + (event.getExtent() instanceof AbstractDelegateExtent));
        }

        @Subscribe public void wrap(EditSessionEvent event) {
            var stage = event.getStage();
            trace.add("register:" + stage + ":" + event.getMaxBlocks());
            event.setExtent(new AbstractDelegateExtent(event.getExtent()) {
                @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 p, T value)
                        throws WorldEditException {
                    trace.add(stage + ":" + p.x());
                    return super.setBlock(p, value);
                }
            });
        }
    }

    private static void requests(EditSession edit) {
        Request.runWithRequest(() -> {
            Request.request().setEditSession(edit);
            assert new com.sk89q.worldedit.session.request.RequestExtent().getMinimumPoint()
                    .equals(edit.getMinimumPoint());
            Request.runWithRequest(() -> { assert Request.request().getEditSession() == null; });
            assert Request.request().getEditSession() == edit;
        });
    }

    private static void edits(WorldEdit api) throws Exception {
        var store = new Storage();
        var first = state("first");
        var second = state("second").toBaseBlock(LinCompoundTag.builder().putString("key", "second").build());
        var builder = api.newEditSessionBuilder().world(store).maxBlocks(4);
        assert builder.getWorld() == store && builder.getMaxBlocks() == 4;
        try (var session = builder.build()) {
            requests(session);
            assert trace.size() == 6 : trace;
            assert trace.get(1).equals("wrapped:BEFORE_CHANGE:true") : trace;
            assert session.isBufferingEnabled() && session.isTrackingHistory();
            session.setMask(p -> !p.equals(B));
            assert !session.setBlock(A.withY(-65), first);
            assert !session.setBlock(B, first);
            assert session.setBlock(A, first);
            assert session.setBlock(A, second);
            assert session.getFullBlock(A) == store.initial;
            assert session.getFullBlockWithBuffer(A) == second;
            session.setMask(null);
            assert session.setBlock(B, first);
            assert session.getBlockChangeCount() == 2;
            try {
                session.setBlock(A, first);
                throw new AssertionError("Missing limit");
            } catch (MaxChangedBlocksException expected) {
                assert expected.getBlockLimit() == 4;
            }
            assert store.values.isEmpty();
            Operations.complete(session.commit());
            assert store.values.get(A) == second && store.values.get(B).toImmutableState() == first;
            try (var target = api.newEditSessionBuilder().world(store).maxBlocks(0).build()) {
                session.undo(target);
                assert store.values.get(A) == store.initial && store.values.get(B) == store.initial;
                session.redo(target);
                assert target.size() == 0 && store.values.get(A) == second;
            }
            assert session.rawSetBlock(B, second);
            assert store.values.get(B).toImmutableState() == first;
            assert session.smartSetBlock(A, first);
            assert store.values.get(A).toImmutableState() == first;
            assert session.getFullBlockWithBuffer(B) == second;
        }
        assert store.values.get(B) == second;
        System.out.println("RF_RESULT edits " + trace);
        trace.clear();
        try (var session = api.newEditSession(store)) {
            session.disableBuffering();
            assert !session.isBufferingEnabled();
            session.setTrackingHistory(false);
            assert session.setBlocks(new CuboidRegion(A, A.add(2, 0, 0)), first) == 3;
            assert session.size() == 0;
            session.setTickingWatchdog(true);
            assert session.isTickingWatchdog();
            for (int i = 0; i < 100; i++) session.getBlockWithBuffer(A);
        }
        System.out.println("RF_RESULT fill " + trace);
        trace.clear();
    }

    private static void failure() throws Exception {
        var store = new Storage();
        var first = state("first");
        var batch = new BatchingExtent(store);
        var limit = new BlockChangeLimiter(batch, 1);
        assert limit.setBlock(B, first);
        assert limit.getCount() == 1;
        limit.setLimit(-1);
        assert limit.setBlock(A, first) && limit.getCount() == 1;
        store.fail = true;
        try {
            Operations.complete(batch.commit());
            throw new AssertionError("Missing delegate exception");
        } catch (Failure failure) {
            assert failure == store.failure && batch.getBlock(A) == first;
        }
        store.fail = false;
        Operations.complete(batch.commit());
        assert store.values.size() == 2;
        var delayed = new SideEffectExtent(store);
        delayed.setPostEditSimulationEnabled(true);
        delayed.setBlock(A, first);
        delayed.setBlock(B, first);
        var op = delayed.commit();
        assert op.resume(new RunContext() {
            private boolean more = true;
            @Override public boolean shouldContinue() {
                boolean was = more;
                more = false;
                return was;
            }
        }) == op;
        Operations.complete(op);
        try {
            limit.setLimit(-2);
            throw new AssertionError("Invalid limit");
        } catch (IllegalArgumentException expected) {
            assert limit.getLimit() == -1;
        }
        assert !trace.isEmpty();
        System.out.println("RF_RESULT retry " + trace);
    }

    private static void restore(EditSessionBuilder builder, BaseBlock block) throws Exception {
        var cells = new ArrayList<BlockVector3>();
        var reads = new ArrayList<BlockVector3>();
        var seen = new ArrayList<BlockVector3>();
        var min = BlockVector3.at(-1, 0, 15);
        var max = BlockVector3.at(0, 1, 16);
        var selection = new CuboidRegion(min, max);
        var source = new Snapshot() {
            boolean failing = true;
            @Override public SnapshotInfo getInfo() { throw new AssertionError(); }
            @Override public LinCompoundTag getChunkTag(BlockVector3 pos) { throw new AssertionError(); }
            @Override public void close() { throw new AssertionError("Caller owns the source"); }
            @Override public Chunk getChunk(BlockVector3 pos) throws IOException, DataException {
                reads.add(pos);
                if (failing) {
                    if (pos.x() < 0) throw new MissingChunkException();
                    if (pos.z() == 0) throw new IOException("IO");
                    throw new DataException("last");
                }
                return point -> {
                    seen.add(point);
                    if (point.equals(min)) throw new DataException("skip this block");
                    return block;
                };
            }
        };
        try (var session = builder.maxBlocks(16).build()) {
            session.setMask(pos -> {
                cells.add(pos);
                return pos.y() == 0 || pos.x() == 0;
            });
            var restore = new SnapshotRestore(source, session, selection);
            assert restore.getChunksAffected() == 4 && reads.isEmpty();
            assert restore.getErrorChunks() == null && restore.getMissingChunks() == null;
            assert restore.getLastErrorMessage() == null;
            session.setMask(null);
            restore.restore();
            assert restore.hadTotalFailure() && restore.getLastErrorMessage().equals("last");
            var failures = restore.getErrorChunks();
            var missing = restore.getMissingChunks();
            assert failures.equals(List.of(BlockVector2.at(0, 0), BlockVector2.at(0, 1)));
            assert missing.equals(List.of(BlockVector2.at(-1, 0), BlockVector2.at(-1, 1)));
            source.failing = false;
            restore.restore();
            assert !restore.hadTotalFailure() && restore.getLastErrorMessage().equals("last");
            assert restore.getErrorChunks().isEmpty() && restore.getMissingChunks().isEmpty();
            assert failures.size() == 2 && missing.size() == 2;
            assert reads.size() == 8 && reads.subList(0, 4).equals(reads.subList(4, 8));
            assert cells.size() == 8 && seen.size() == 6;
            assert session.getBlockChangeCount() == 5 : session.getBlockChangeCount();
            System.out.println("RF_RESULT restore " + cells + " " + reads + " " + seen);
        }
        var first = BlockVector3.at(-17, 11, 2);
        var second = BlockVector3.at(16, 2, -1);
        var third = BlockVector3.at(-18, 12, 3);
        var points = List.of(first, second, third, first);
        var custom = new NullRegion() {
            @Override public Iterator<BlockVector3> iterator() { return points.iterator(); }
        };
        var loaded = new ArrayList<BlockVector2>();
        var store = new ChunkStore() {
            @Override public boolean isValid() { return true; }
            @Override public Chunk getChunk(BlockVector2 pos, World world) {
                assert world == builder.getWorld();
                loaded.add(pos);
                return point -> {
                    seen.add(point);
                    return block;
                };
            }
        };
        seen.clear();
        try (var session = builder.maxBlocks(16).build()) {
            var old = new com.sk89q.worldedit.world.snapshot.SnapshotRestore(store, session, custom);
            assert old.getChunksAffected() == 2;
            old.restore();
            assert !old.hadTotalFailure();
            assert seen.equals(List.of(first, third, first, second));
            assert seen.get(0) == first && seen.get(2) == first;
            assert loaded.equals(List.of(BlockVector2.at(-2, 0), BlockVector2.at(1, -1)));
            var empty = new SnapshotRestore(source, session, new NullRegion());
            empty.restore();
            assert empty.getChunksAffected() == 0 && empty.hadTotalFailure();
            System.out.println("RF_RESULT sparse " + loaded + " " + seen);
        }
        seen.clear();
        try (var session = builder.maxBlocks(1).build()) {
            var limited = new SnapshotRestore(source, session, custom);
            try {
                limited.restore();
                throw new AssertionError("Missing change limit");
            } catch (MaxChangedBlocksException expected) {
                assert expected.getBlockLimit() == 1;
            }
            assert seen.equals(List.of(first, third));
            assert limited.getErrorChunks().isEmpty() && limited.getMissingChunks().isEmpty();
            System.out.println("RF_RESULT prefix " + seen);
        }
    }

    private static Player player(Storage store, BlockBag inventory) {
        return (Player) Proxy.newProxyInstance(Player.class.getClassLoader(), new Class<?>[]{Player.class},
            (self, method, params) -> switch (method.getName()) {
                case "getExtent" -> store;
                case "isPlayer" -> true;
                case "hasPermission" -> {
                    assert params[0].equals("worldedit.setnbt");
                    yield false;
                }
                case "getInventoryBlockBag" -> inventory;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
    }

    @SuppressWarnings("deprecation")
    private static void settings(LocalSession local, Player actor, Storage store, BlockBag inventory) {
        assert !local.isUsingInventory() && local.getBlockBag(actor) == null;
        assert local.isTickingWatchdog() && local.getTimeZone().equals(ZoneId.systemDefault());
        local.setTimezone(ZoneId.of("UTC"));
        var repo = new SnapshotRepository(".");
        var legacy = new com.sk89q.worldedit.world.snapshot.Snapshot(repo, "before.zip");
        var modern = SnapshotInfo.create(URI.create("snapfs:now"), ZonedDateTime.parse("2025-02-03T12:34Z"));
        local.setSnapshot(legacy);
        local.setSnapshotExperimental(modern);
        assert local.getSnapshot() == legacy && local.getSnapshotExperimental() == modern;
        local.setSnapshot(null);
        assert local.getSnapshot() == null && local.getSnapshotExperimental() == modern;
        local.setSnapshotExperimental(null);
        assert local.getSnapshotExperimental() == null && local.getTimeZone().equals(ZoneId.of("UTC"));

        local.setUseInventory(true);
        local.setBlockChangeLimit(4);
        local.setTickingWatchdog(false);
        local.setFastMode(true);
        // The NONE preset disables only exposed effects. Non-exposed defaults remain enabled.
        assert !local.hasFastMode() && local.getSideEffectSet() == SideEffectSet.none();
        local.setFastMode(false);
        assert !local.hasFastMode();
        local.setSideEffectSet(SideEffectSet.none());
        Mask mask = A::equals;
        local.setMask(mask);
        Request.runWithRequest(() -> {
            try (var edit = local.createEditSession(actor)) {
                assert Request.request().getEditSession() == edit;
                assert edit.getWorld() == store && edit.getBlockChangeLimit() == 4;
                assert local.getMask() == mask && edit.getMask() == mask;
                assert local.getBlockBag(actor) == inventory && edit.getBlockBag() == inventory;
                assert !edit.isTickingWatchdog() && edit.getSurvivalExtent().hasStripNbt();
                assert edit.getSideEffectApplier() == SideEffectSet.none();
            }
        });
        local.setUseInventory(false);
        var other = new Storage();
        local.setWorldOverride(other);
        try (var edit = local.createEditSession(actor)) {
            assert edit.getWorld() == other && edit.getBlockBag() == null;
        }
        local.setWorldOverride(null);
        System.out.println("RF_RESULT settings " + trace);
        trace.clear();
    }

    private static EditSession write(LocalSession local, Player actor, String id) throws Exception {
        try (var edit = local.createEditSession(actor)) {
            var tagged = state(id).toBaseBlock(LinCompoundTag.builder().putString("key", id).build());
            assert !edit.setBlock(B, tagged) && edit.setBlock(A, tagged);
            return edit;
        }
    }

    private static void failure(LocalSession local, Player actor, Storage store, boolean undo) {
        store.fail = true;
        try {
            if (undo) local.undo(null, actor);
            else local.redo(null, actor);
            throw new AssertionError("Missing replay failure");
        } catch (RuntimeException expected) {
            assert expected.getCause() == store.failure : expected;
        } finally {
            store.fail = false;
        }
    }

    private static List<String> locations(Iterator<LocatedBlock> entries) {
        List<String> rows = new ArrayList<>();
        entries.forEachRemaining(block -> rows.add(block.location() + "=" + block.block().getBlockType().id()));
        return rows;
    }

    private static List<String> replay(Iterator<Change> changes) {
        List<String> rows = new ArrayList<>();
        changes.forEachRemaining(raw -> {
            var change = (BlockChange) raw;
            assert change.previous().equals(change.current());
            rows.add(change.position() + "=" + change.current().getBlockType().id());
        });
        return rows;
    }

    @SuppressWarnings({"deprecation", "removal"})
    private static void located(WorldEdit api) throws WorldEditException {
        var first = state("first").toBaseBlock();
        var second = state("second").toBaseBlock();
        var tagged = state("tagged").toBaseBlock(LinCompoundTag.builder().putString("key", "retained").build());
        var initial = new LocatedBlock(A, first);
        assert initial.getLocation() == A && initial.getBlock() == first;
        var ordered = new LocatedBlockList(List.of(initial, new LocatedBlock(B, second)));
        ordered.add(A, tagged);
        var other = A.add(11, 0, 0);
        ordered.add(new LocatedBlock(other, first));
        assert ordered.get(A).equals(tagged) && ordered.get(BlockVector3.ZERO) == null;
        assert ordered.containsLocation(B) && !ordered.containsLocation(BlockVector3.ZERO);
        System.out.println("RF_RESULT located-order " + ordered.size() + " " + locations(ordered.iterator()));
        System.out.println("RF_RESULT located-reverse " + locations(ordered.reverseIterator()));

        var output = new Storage();
        var write = new SetLocatedBlocks(output, ordered);
        output.fail = true;
        try {
            Operations.complete(write);
            throw new AssertionError("Expected the destination failure");
        } catch (Failure problem) {
            assert problem == output.failure && output.values.isEmpty();
        }
        trace.clear();
        output.fail = false;
        write.cancel();
        Operations.complete(write);
        assert output.getFullBlock(A).equals(tagged);
        System.out.println("RF_RESULT located-retry " + trace);
        trace.clear();
        ordered.clear();
        ordered.add(B, first);
        Operations.complete(write);
        System.out.println("RF_RESULT located-rebind " + trace + " " + ordered.size() + " " + ordered.get(A));

        var config = api.getConfiguration();
        var previous = config.extendedYLimit;
        try {
            config.extendedYLimit = true;
            var tall = new LocatedBlockList();
            config.extendedYLimit = false;
            tall.add(A.withY(-12000), first);
            tall.add(B.withY(12000), tagged);
            System.out.println("RF_RESULT located-tall " + locations(tall.iterator()));
        } finally {
            config.extendedYLimit = previous;
        }
        var pattern = new BlockPattern(first);
        assert pattern.applyBlock(B).equals(first);
        pattern.setBlock(tagged);
        assert pattern.applyBlock(A).equals(tagged);
        System.out.println("RF_RESULT located-fill " + pattern.getBlock().getBlockType().id());
        var changes = new BlockOptimizedHistory();
        changes.add(new BlockChange(A, first, second));
        changes.add(new BlockChange(B, second, first));
        changes.add(new BlockChange(A, second, tagged));
        assert changes.size() == 2;
        System.out.println("RF_RESULT located-undo " + replay(changes.backwardIterator()));
        System.out.println("RF_RESULT located-redo " + replay(changes.forwardIterator()));
        trace.clear();
    }

    @SuppressWarnings("deprecation")
    private static void factory(WorldEdit api) {
        assert WorldEdit.logger.getName().equals(WorldEdit.class.getName());
        var provider = api.getEditSessionFactory();
        assert provider == api.getEditSessionFactory();
        var store = new Storage();
        var bag = inventory();
        var actor = player(store, bag);
        var events = new ArrayList<EditSessionEvent>();
        var listener = new Object() {
            @Subscribe public void created(EditSessionEvent event) { events.add(event); }
        };
        api.getEventBus().register(listener);
        try {
            for (int i = 0; i < 4; i++) {
                events.clear();
                int limit = i - 1;
                try (var edit = switch (i) {
                    case 0 -> provider.getEditSession(store, limit);
                    case 1 -> provider.getEditSession(store, limit, actor);
                    case 2 -> provider.getEditSession(store, limit, bag);
                    default -> provider.getEditSession(store, limit, bag, actor);
                }) {
                    assert edit.getWorld() == store && edit.getBlockChangeLimit() == limit;
                    assert edit.getBlockBag() == (i >= 2 ? bag : null);
                    assert events.size() == 3 : events;
                    for (var event : events) {
                        assert event.getWorld() == store && event.getMaxBlocks() == limit;
                        assert event.getActor() == ((i & 1) == 0 ? null : actor);
                    }
                }
            }
        } finally {
            api.getEventBus().unregister(listener);
        }
        var standalone = new EditSessionFactory();
        for (Runnable call : List.<Runnable>of(
                () -> standalone.getEditSession(store, 0),
                () -> standalone.getEditSession(store, 0, actor),
                () -> standalone.getEditSession(store, 0, bag),
                () -> standalone.getEditSession(store, 0, bag, actor))) {
            try {
                call.run();
                throw new AssertionError("Standalone base factory created an edit");
            } catch (RuntimeException expected) {
                assert expected.getClass() == RuntimeException.class;
                assert expected.getMessage().equals("Method needs to be implemented");
            }
        }
        System.out.println("RF_RESULT factory " + WorldEdit.logger.getName() + " " + trace);
    }

    private static BlockBag inventory() {
        return new BlockBag() {
            @Override public void fetchBlock(BlockState state) { throw new AssertionError(); }
            @Override public void storeBlock(BlockState state, int amount) { throw new AssertionError(); }
            @Override public void flushChanges() {}
            @Override public void addSourcePosition(Location pos) { throw new AssertionError(); }
            @Override public void addSingleSourcePosition(Location pos) { throw new AssertionError(); }
        };
    }

    private static void sessions() throws Exception {
        var local = new LocalSession();
        var store = new Storage();
        var inventory = inventory();
        var actor = player(store, inventory);
        settings(local, actor, store, inventory);
        int capacity = LocalSession.MAX_HISTORY_SIZE;
        try {
            assert local.undo(null, actor) == null && local.redo(null, actor) == null;
            LocalSession.MAX_HISTORY_SIZE = 2;
            local.remember(write(local, actor, "first"));
            var second = write(local, actor, "second");
            local.remember(second);
            var third = write(local, actor, "third");
            local.remember(third);
            assert store.values.size() == 1 && store.getFullBlock(A).getNbt() == null;
            local.setWorldOverride(new Storage());
            local.setBlockChangeLimit(0);
            local.setMask(point -> false);
            assert local.undo(null, actor) == third;
            assert store.getBlock(A).getBlockType().id().equals("test:second");
            assert local.undo(null, actor) == second && local.undo(null, actor) == null;
            assert store.getBlock(A).getBlockType().id().equals("test:first");
            try (var empty = local.createEditSession(actor)) {
                local.remember(empty);
            }
            assert local.redo(null, actor) == second;
            assert store.getBlock(A).getBlockType().id().equals("test:second");
            local.setWorldOverride(null);
            local.setBlockChangeLimit(-1);
            local.setMask(A::equals);
            var branch = write(local, actor, "branch");
            local.remember(branch);
            assert local.redo(null, actor) == null;
            System.out.println("RF_RESULT history " + trace);
            trace.clear();

            failure(local, actor, store, true);
            assert local.undo(null, actor) == second;
            failure(local, actor, store, false);
            assert local.redo(null, actor) == second;
            assert local.redo(null, actor) == branch;
            assert store.getBlock(A).getBlockType().id().equals("test:branch");
            local.clearHistory();
            assert local.undo(null, actor) == null && local.redo(null, actor) == null;
            LocalSession.MAX_HISTORY_SIZE = 0;
            local.remember(branch);
            assert local.undo(null, actor) == null;
            System.out.println("RF_RESULT replay " + trace);
        } finally {
            LocalSession.MAX_HISTORY_SIZE = capacity;
        }
    }

    private static void filters(WorldEdit api) throws Exception {
        var store = new Storage();
        var region = new CuboidRegion(A, A.add(3, 0, 0));
        var first = state("filter");
        try (var edit = api.newEditSession(store)) {
            var search = Set.of(store.initial);
            assert edit.countBlocks(region, search) == 4;
            assert edit.countBlocks(region, A::equals) == 1;
            assert edit.replaceBlocks(region, search, first) == 4;
            assert edit.countBlocks(region, search) == 4;
            Operations.complete(edit.commit());
            assert edit.countBlocks(region, search) == 0;
            assert edit.replaceBlocks(region, A::equals, store.initial) == 1;
        }
        assert store.getFullBlock(A) == store.initial;
        assert store.getBlock(A.add(1, 0, 0)) == first;
        assert store.values.size() == 4;
        try (var edit = api.newEditSessionBuilder().world(store).maxBlocks(1).build()) {
            try {
                edit.replaceBlocks(region, point -> true, state("limited"));
                throw new AssertionError("Missing replacement limit");
            } catch (MaxChangedBlocksException limit) {
                assert limit.getBlockLimit() == 1 && edit.size() == 1;
            }
        }
        System.out.println("RF_RESULT filter " + trace);
        trace.clear();

        var centered = new Storage();
        try (var edit = api.newEditSession(centered)) {
            assert edit.center(new CuboidRegion(BlockVector3.at(-4, -2, 4), BlockVector3.at(-1, 1, 7)), first) == 8;
            assert edit.center(new CuboidRegion(BlockVector3.at(1, 400, 5), BlockVector3.at(3, 402, 7)), first) == 1;
        }
        assert centered.values.size() == 9;
        assert centered.getBlock(BlockVector3.at(-3, -1, 6)) == first;
        assert centered.getBlock(BlockVector3.at(-2, 0, 5)) == first;
        assert centered.getBlock(BlockVector3.at(2, 319, 6)) == first;
        System.out.println("RF_RESULT center " + trace);
        trace.clear();
    }

    private static void stacking(WorldEdit api) throws Exception {
        var store = new Storage();
        var one = state("one");
        var two = state("two");
        var next = A.add(1, 0, 0);
        store.values.put(A, one.toBaseBlock());
        store.values.put(next, two.toBaseBlock());
        var region = new CuboidRegion(next, A);
        try (var edit = api.newEditSession(store)) {
            assert edit.stackCuboidRegion(region, BlockVector3.UNIT_X, 2, true) == 4;
            assert edit.stackRegionBlockUnits(region, BlockVector3.at(-2, 0, 0), 1, false, false, A::equals) == 1;
            for (var delta : List.of(BlockVector3.ZERO, BlockVector3.UNIT_X, BlockVector3.at(Integer.MIN_VALUE, 0, 0))) {
                try {
                    edit.stackRegionBlockUnits(region, delta, 1, false, false, null);
                    throw new AssertionError("Missing overlap failure");
                } catch (RegionOperationException expected) {
                    assert expected.getRichMessage() != null;
                    trace.add(expected.getMessage());
                }
            }
            try {
                edit.stackCuboidRegion(region, BlockVector3.ZERO, 1, false, false, null);
                throw new AssertionError("Missing cuboid overlap failure");
            } catch (AssertionError error) {
                assert error.getCause() instanceof RegionOperationException : error;
            }
            try {
                edit.stackRegionBlockUnits(region, next, 0, true, true, null);
                throw new AssertionError("Missing invalid count");
            } catch (IllegalArgumentException expected) {
                assert expected.getMessage().equals("count >= 1 required");
            }
        }
        assert store.values.size() == 7;
        assert store.getBlock(A.add(4, 0, 0)) == one && store.getBlock(A.add(5, 0, 0)) == two;
        assert store.getBlock(A.add(-2, 0, 0)) == one;
        System.out.println("RF_RESULT stack " + trace);
        trace.clear();
    }

    private static void movement(WorldEdit api) throws Exception {
        var first = state("first");
        var second = state("second");
        var replacement = state("empty");
        var next = A.add(1, 0, 0);
        var after = A.add(2, 0, 0);
        var cold = new BiomeType("test:cold");
        var warm = new BiomeType("test:warm");
        var store = new Storage();
        var view = new ForgetfulExtentBuffer(store, point -> !B.equals(point));
        var buffered = (FlatRegion) view.asRegion();
        assert buffered.getMinimumPoint().equals(BlockVector3.ZERO);
        assert view.setBlock(next, first) && view.setBlock(A, second) && view.setBlock(next, second);
        assert view.setBlock(B, replacement) && !buffered.contains(B);
        assert buffered.getMinimumPoint().equals(A) && buffered.getMaximumPoint().equals(B);
        assert buffered.iterator().next() == next && view.applyBlock(next).toImmutableState() == second;
        assert view.getFullBlock(next) == store.initial && store.getBlock(B) == replacement;
        assert view.setBiome(A, cold) && view.setBiome(A.add(0, 2, 0), warm);
        var columns = buffered.asFlatRegion().iterator();
        assert columns.next().equals(A.toBlockVector2()) && !columns.hasNext();
        assert new BiomeReplace(store, view).apply(A) && store.getBiome(A) == cold;

        store.values.put(A, first.toBaseBlock());
        store.values.put(next, second.toBaseBlock());
        store.biomes.put(next, warm);
        try (var edit = api.newEditSession(store)) {
            var region = new CuboidRegion(A, next);
            int count = edit.moveRegion(region, BlockVector3.UNIT_X, 1, false, true, null, replacement);
            assert count == 4 : count;
            try {
                edit.moveRegion(new NullRegion(), A, 1, false, true, null, replacement);
                throw new AssertionError("Missing non-flat check");
            } catch (IllegalArgumentException expected) {
                assert expected.getMessage().contains("non-flat");
            }
        }
        assert store.getBlock(A) == replacement && store.getBlock(next) == first && store.getBlock(after) == second;
        assert store.getBiome(next) == cold && store.getBiome(after) == warm;
        try (var edit = api.newEditSession(store)) {
            assert edit.moveRegion(new CuboidRegion(next, next), BlockVector3.UNIT_X, 3, false, replacement) == 1;
        }
        assert store.getBlock(next) == replacement && store.getBlock(next.add(3, 0, 0)) == first;
        System.out.println("RF_RESULT move " + trace);
        trace.clear();
    }

    private static void resizing() throws RegionOperationException {
        var storage = new Storage();
        var cube = new CuboidRegion(storage, BlockVector3.at(4, 318, 3), BlockVector3.at(1, -64, 3));
        cube.expand(BlockVector3.at(3, 2, -4), BlockVector3.at(-1, -5, 0));
        assert cube.getPos1().equals(BlockVector3.at(7, 319, -1));
        assert cube.getPos2().equals(BlockVector3.at(0, -64, 3));
        cube.contract(BlockVector3.at(-9, 3, 0), BlockVector3.at(2, -5, 0));
        assert cube.getPos1().equals(BlockVector3.at(0, 314, -1));
        assert cube.getPos2().equals(BlockVector3.at(0, -61, 3));
        var point = BlockVector3.at(Integer.MAX_VALUE, 2, 3);
        cube = new CuboidRegion(point, point);
        cube.expand(BlockVector3.UNIT_X);
        assert cube.getPos1().x() == Integer.MIN_VALUE && cube.getPos2() == point;
        try {
            cube.contract(BlockVector3.UNIT_X, null);
            throw new AssertionError("Missing vector");
        } catch (NullPointerException expected) {
            assert cube.getPos1().x() == Integer.MIN_VALUE + 1;
        }
        var polygon = new Polygonal2DRegion(storage, List.of(
            BlockVector2.at(1, 2), BlockVector2.at(4, 5), BlockVector2.at(8, 2)), 2, 7);
        polygon.expand(BlockVector3.at(0, 2, 0), BlockVector3.at(0, -3, 0));
        assert polygon.getMinimumY() == -1 && polygon.getMaximumY() == 9;
        polygon.contract(BlockVector3.at(0, 14, 0), BlockVector3.at(0, -3, 0));
        assert polygon.getMinimumY() == 6 && polygon.getMaximumY() == 13;
        reject(() -> polygon.expand(BlockVector3.UNIT_Y, BlockVector3.UNIT_X));
        assert polygon.getMaximumY() == 14;
        reject(() -> polygon.contract(BlockVector3.UNIT_Z));
        reject(() -> new NullRegion().shift(BlockVector3.ZERO));
        var selection = new RequestSelection();
        Request.runWithRequest(() -> {
            var local = new LocalSession();
            local.setRegionSelector(storage, new CuboidRegionSelector(storage, A, A));
            Request.request().setSession(local);
            Request.request().setWorld(storage);
            try {
                selection.expand(BlockVector3.UNIT_X);
                selection.contract(BlockVector3.UNIT_X);
                selection.shift(BlockVector3.UNIT_Z);
            } catch (RegionOperationException failure) {
                throw new AssertionError(failure);
            }
            assert selection.getMinimumPoint().equals(A.add(1, 0, 1));
            assert selection.getMaximumPoint().equals(selection.getMinimumPoint());
        });
        System.out.println("RF_RESULT resize " + trace);
        trace.clear();
    }

    @FunctionalInterface
    private interface RegionEdit {
        void run() throws RegionOperationException;
    }

    private static void reject(RegionEdit operation) {
        try {
            operation.run();
            throw new AssertionError("Missing region rejection");
        } catch (RegionOperationException expected) {
            trace.add(expected.getMessage());
        }
    }

    @SuppressWarnings("deprecation")
    private static void surfaces(WorldEdit api) throws Exception {
        var cube = new CuboidRegion(BlockVector3.at(2, 2, 2), BlockVector3.ZERO);
        var walls = cube.getWalls();
        var faces = cube.getFaces();
        assert !faces.contains(BlockVector3.ONE);
        assert faces.contains(BlockVector3.at(1, 2, 1)) && !walls.contains(BlockVector3.at(1, 2, 1));
        var visited = new ArrayList<BlockVector3>();
        faces.forEach(visited::add);
        assert visited.size() == 54 && Set.copyOf(visited).size() == 26;
        reject(() -> walls.expand(BlockVector3.UNIT_X));
        reject(() -> walls.contract(BlockVector3.UNIT_X));
        var mutable = new ArrayList<Region>(List.of(walls, faces));
        var both = new RegionIntersection(mutable);
        mutable.clear();
        assert both.getMinimumPoint().equals(BlockVector3.ZERO);
        assert both.getMaximumPoint().equals(BlockVector3.at(2, 2, 2));
        var buffer = new ForgetfulExtentBuffer(new Storage()).asRegion();
        try {
            buffer.shift(BlockVector3.UNIT_Y);
            throw new AssertionError("Mutable buffer view");
        } catch (UnsupportedOperationException expected) {
            assert expected.getMessage().equals("Cannot change the size of this region");
        }
        System.out.println("RF_RESULT faces " + visited + " " + trace);
        trace.clear();
        var store = new Storage();
        try (var edit = api.newEditSession(store)) {
            var block = state("outline");
            trace.add("walls:" + edit.makeCuboidWalls(cube, block));
            trace.add("faces:" + edit.makeCuboidFaces(cube, block));
        }
        assert store.values.size() == 26 && !store.values.containsKey(BlockVector3.ONE);
        System.out.println("RF_RESULT outline " + trace);
        trace.clear();
    }

    private static void chunks() {
        var calls = new ArrayList<BlockVector3>();
        var sparse = new AbstractRegion(null) {
            @Override public BlockVector3 getMinimumPoint() { return BlockVector3.at(-1, -1, -1); }
            @Override public BlockVector3 getMaximumPoint() { return BlockVector3.ZERO; }
            @Override public boolean contains(BlockVector3 p) {
                calls.add(p);
                return p.x() == p.y();
            }
            @Override public void expand(BlockVector3... changes) { throw new UnsupportedOperationException(); }
            @Override public void contract(BlockVector3... changes) { throw new UnsupportedOperationException(); }
        };
        var iter = sparse.iterator();
        assert calls.size() == 1;
        assert iter.hasNext() && iter.next().equals(sparse.getMinimumPoint()) && calls.size() == 4;
        assert iter.next().equals(BlockVector3.at(0, 0, -1));
        assert iter.next().equals(BlockVector3.at(-1, -1, 0));
        assert iter.next().equals(BlockVector3.ZERO) && !iter.hasNext();
        try {
            iter.next();
            throw new AssertionError("Missing end of iterator");
        } catch (NoSuchElementException expected) {
            assert calls.size() == 8;
        }
        assert sparse.getChunks().equals(Set.of(BlockVector2.at(-1, -1), BlockVector2.at(-1, 0)));
        assert sparse.getChunkCubes().equals(Set.of(BlockVector3.at(-1, -1, -1), BlockVector3.at(0, 0, -1),
            BlockVector3.at(-1, -1, 0), BlockVector3.ZERO));
        assert calls.size() == 20;
        System.out.println("RF_RESULT chunk-calls " + calls);

        var cube = new CuboidRegion(BlockVector3.at(-17, -1, 15), BlockVector3.at(16, 16, 16));
        assert cube.getChunks().size() == 8 && cube.getChunkCubes().size() == 24;
        assert cube.getChunkCubes().contains(BlockVector3.at(-2, -1, 0));
        var longRow = new CuboidRegion(BlockVector3.at(-16, 0, 0), BlockVector3.at(16 * 1025, 0, 0));
        assert longRow.getChunks().size() == 1027 && longRow.getChunkCubes().size() == 1027;
        var corner = new CuboidRegion(BlockVector3.at(Integer.MIN_VALUE, 0, -1),
            BlockVector3.at(Integer.MIN_VALUE + 1, 0, -1));
        assert corner.getChunks().equals(Set.of(BlockVector2.at(Integer.MIN_VALUE >> 4, -1)));
        var selection = new RequestSelection();
        Request.runWithRequest(() -> {
            assert selection.getChunks().isEmpty() && selection.getChunkCubes().isEmpty();
            var local = new LocalSession();
            var world = new Storage();
            local.setRegionSelector(world, new CuboidRegionSelector(world, cube.getPos1(), cube.getPos2()));
            Request.request().setSession(local);
            Request.request().setWorld(world);
            assert selection.getChunks().equals(cube.getChunks());
            assert selection.getChunkCubes().equals(cube.getChunkCubes());
        });
        System.out.println("RF_RESULT sections " + cube.getChunks() + " " + cube.getChunkCubes());
    }

    private static void weatherBlocks() {
        for (var name : List.of("ice", "snow_block", "coarse_dirt", "lava")) {
            BlockType.REGISTRY.register("minecraft:" + name, new BlockType("minecraft:" + name));
        }
        var layers = new IntegerProperty("layers", List.of(1, 2, 3, 4, 5, 6, 7, 8));
        var level = new IntegerProperty("level", List.of(0, 1, 2));
        BlockType.REGISTRY.register("minecraft:snow", new BlockType("minecraft:snow") {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of("layers", layers); }
        });
        BlockType.REGISTRY.register("minecraft:water", new BlockType("minecraft:water") {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of("level", level); }
        });
    }

    @SuppressWarnings("deprecation")
    private static void weather(WorldEdit api) throws Exception {
        var sky = foliage("weather-air", true, false);
        var stone = foliage("weather-base", false, false);
        var plant = foliage("weather-plant", false, true);
        var ice = BlockTypes.ICE.getDefaultState();
        var water = BlockTypes.WATER.getDefaultState();
        var snow = BlockTypes.SNOW.getDefaultState();
        Property<Integer> layers = BlockTypes.SNOW.getProperty("layers");
        Property<Integer> level = BlockTypes.WATER.getProperty("level");
        var center = BlockVector3.ZERO;
        var above = BlockVector3.UNIT_Y;
        var east = BlockVector3.UNIT_X;
        var west = BlockVector3.UNIT_MINUS_X;
        class Climate extends NullWorld {
            final Map<BlockVector3, BlockState> values = new HashMap<>();
            final List<BlockVector3> placements = new ArrayList<>();
            int visits;
            int order;

            @Override public int getMinY() { return -4; }
            @Override public int getMaxY() { return 4; }
            @Override public BlockState getBlock(BlockVector3 p) {
                visits++;
                order = order * 31 + p.x() * 149 + p.z() * 11 + p.y();
                return values.getOrDefault(p, sky);
            }
            @Override public BaseBlock getFullBlock(BlockVector3 p) { return getBlock(p).toBaseBlock(); }
            @Override public boolean canPlaceAt(BlockVector3 p, BlockState state) {
                placements.add(p);
                return p.x() != 1;
            }
            @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 p, T value,
                    SideEffectSet effects) {
                values.put(p, value.toImmutableState());
                return true;
            }
        }
        for (boolean normal : List.of(true, false)) {
            var land = new Climate();
            land.values.put(center, BlockTypes.DIRT.getDefaultState());
            land.values.put(above, plant);
            land.values.put(west, BlockTypes.COARSE_DIRT.getDefaultState());
            land.values.put(east, BlockTypes.DIRT.getDefaultState());
            land.values.put(east.add(above), water);
            try (var edit = api.newEditSession(land)) {
                int count = edit.green(center, 1, 2, normal);
                assert count == (normal ? 1 : 2) : count;
                System.out.println("RF_RESULT weather-green " + normal + " " + count);
            }
            assert land.values.get(center).getBlockType() == BlockTypes.GRASS_BLOCK;
            assert land.values.get(east).getBlockType() == BlockTypes.DIRT;
        }
        var lake = new Climate();
        lake.values.put(center, snow);
        lake.values.put(west, ice);
        lake.values.put(east, ice);
        lake.values.put(east.add(above), plant);
        lake.values.put(BlockVector3.at(0, -2, 1), ice);
        try (var edit = api.newEditSession(lake)) {
            int count = edit.thaw(center, 1, 2);
            assert count == 2 : count;
            System.out.println("RF_RESULT weather-thaw " + count);
        }
        assert lake.values.get(center).getBlockType() == BlockTypes.AIR;
        assert lake.values.get(west).getBlockType() == BlockTypes.WATER;
        assert lake.values.get(east) == ice;
        var pages = new Climate();
        try (var edit = api.newEditSession(pages)) {
            assert edit.thaw(center.withY(-70), 17.75, 1) == 0;
            assert pages.visits > 512;
            System.out.println("RF_RESULT weather-pages " + pages.visits + " " + pages.order);
        }
        var pile = new Climate();
        var cover = new SnowSimulator(pile, true);
        var weatherContext = new EditContext();
        weatherContext.setDestination(pile);
        var factory = new Snow(true);
        assert factory.toString().equals("snow stacker");
        var fromContext = (SnowSimulator) factory.createFromContext(weatherContext);
        pile.values.put(above, snow.with(layers, 2));
        assert !fromContext.isGround(above);
        assert new Snow(false).createFromContext(weatherContext) != fromContext;
        assert fromContext.getAffected() == 0;
        pile.values.put(center, stone);
        for (int size : List.of(2, 7, 8)) {
            pile.values.put(above, snow.with(layers, size));
            assert !cover.isGround(above) && cover.isGround(center);
            assert !cover.apply(center, 0);
            var result = pile.values.get(above);
            if (size == 2) assert result.getState(layers) == 3;
            else assert result.getBlockType() == BlockTypes.SNOW_BLOCK;
        }
        assert cover.getAffected() == 3 && pile.placements.isEmpty();
        System.out.println("RF_RESULT weather-pile " + cover.getAffected());
        var pond = new Climate();
        pond.values.put(center, water.with(level, 0));
        pond.values.put(east, water.with(level, 2));
        try (var edit = api.newEditSession(pond)) {
            assert edit.simulateSnow(new CuboidRegion(center, east), true) == 1;
        }
        assert pond.values.get(center) == ice && pond.values.get(east).getState(level) == 2;
        System.out.println("RF_RESULT weather-level " + pond.values.get(east).getState(level));
        var field = new Climate();
        field.values.put(center, stone);
        field.values.put(east, stone);
        try (var edit = api.newEditSession(field)) {
            assert edit.simulateSnow(center, 1, 2) == 1;
        }
        assert field.placements.size() == 2 && field.values.get(above) == snow;
        System.out.println("RF_RESULT weather-placement " + field.placements);
        var empty = new Climate();
        try (var edit = api.newEditSession(empty)) {
            assert edit.green(center, 0, false) == 0;
            assert edit.thaw(center, 0) == 0;
            assert edit.simulateSnow(center, 0) == 0;
        }
        System.out.println("RF_RESULT weather-legacy " + empty.visits);
    }

    private static void morph(WorldEdit api) throws Exception {
        var zero = BlockVector3.ZERO;
        var sky = foliage("morph-air", true, false);
        var stone = foliage("morph-rock", false, false);
        var liquid = new BlockType("test:morph-liquid") {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of(); }
            @Override public BlockMaterial getMaterial() {
                return new PassthroughBlockMaterial(super.getMaterial()) {
                    @Override public boolean isLiquid() { return true; }
                };
            }
        }.getDefaultState();
        class Hill extends NullWorld {
            final Map<BlockVector3, BlockState> cells = new HashMap<>();
            @Override public int getMinY() { return -32; }
            @Override public int getMaxY() { return 32; }
            @Override public BlockState getBlock(BlockVector3 p) { return cells.getOrDefault(p, sky); }
            @Override public BaseBlock getFullBlock(BlockVector3 p) { return getBlock(p).toBaseBlock(); }
            @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 p, T b, SideEffectSet fx) {
                cells.put(p, b.toImmutableState());
                return true;
            }
        }
        var hill = new Hill();
        hill.cells.put(zero, stone);
        hill.cells.put(BlockVector3.UNIT_MINUS_Z, liquid);
        hill.cells.put(BlockVector3.UNIT_MINUS_X, liquid);
        hill.cells.put(BlockVector3.UNIT_Y, stone);
        hill.cells.put(BlockVector3.UNIT_MINUS_Y, stone);
        try (var edit = api.newEditSession(hill)) {
            int count = edit.morph(zero, 0, 4, 1, 0, 0);
            int saved = edit.size();
            edit.enableStandardMode();
            assert saved == edit.size();
            System.out.println("RF_RESULT morph-tie " + count + " " + saved);
        }
        // North and west are liquid, east and south air. Air reaches two first.
        assert hill.getBlock(zero) == sky;

        for (boolean erode : List.of(false, true)) {
            var field = new Hill();
            field.cells.put(zero, stone);
            try (var edit = api.newEditSession(field)) {
                int count = edit.morph(zero, 4.5, 1, erode ? 1 : 0, 1, 4);
                System.out.println("RF_RESULT morph-grow " + erode + " " + count + " " + edit.size());
            }
            long solid = field.cells.values().stream().filter(b -> b == stone).count();
            assert erode ? solid == 0 : solid == 129 : solid;
        }
        var prefix = new ArrayList<BlockVector3>();
        try (var edit = api.newEditSessionBuilder().world(new Hill()).maxBlocks(2).build()) {
            edit.setMask(p -> prefix.add(p));
            try {
                edit.morph(zero, 0, 1, 0, 1, 0);
                throw new AssertionError("morph exceeded limit");
            } catch (MaxChangedBlocksException expected) {
                assert edit.size() == 2;
                System.out.println("RF_RESULT morph-limit " + prefix);
            }
        }
        var failure = new IllegalStateException("material");
        var bad = new Hill();
        var broken = new BlockType("test:morph-broken") {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of(); }
            @Override public BlockMaterial getMaterial() { throw failure; }
        }.getDefaultState();
        bad.cells.put(zero, broken);
        try (var edit = api.newEditSession(bad)) {
            try {
                edit.morph(zero, 0, 1, 1, 0, 0);
                throw new AssertionError("material failure");
            } catch (IllegalStateException expected) {
                assert expected == failure && edit.size() == 0;
                System.out.println("RF_RESULT morph-failure " + expected.getMessage());
            }
            try {
                edit.morph(zero, -2, 0, 1, 0, 1);
                throw new AssertionError("negative width");
            } catch (NegativeArraySizeException expected) {
                System.out.println("RF_RESULT morph-negative " + edit.size());
            }
        }
    }

    private static void flow(WorldEdit api) throws Exception {
        var center = BlockVector3.at(7, -12, 8);
        var pending = center.add(8, 0, 0);
        var probes = new ArrayList<BlockVector3>();
        var applied = new ArrayList<BlockVector3>();
        var failure = new Failure();
        class Visits extends BreadthFirstSearch {
            Visits() {
                super(p -> {
                    applied.add(p);
                    if (p == center) throw failure;
                    return p == pending;
                });
                assert getDirections().iterator().next() == BlockVector3.UNIT_MINUS_Y;
                getDirections().clear();
                addDiagonal();
                getDirections().add(BlockVector3.UNIT_Y);
            }

            @Override protected boolean isVisitable(BlockVector3 from, BlockVector3 to) {
                probes.add(to);
                visit(to);
                return false;
            }
        }
        var visits = new Visits();
        visits.visit(center);
        visits.visit(pending);
        visits.cancel();
        try {
            visits.resume(null);
            throw new AssertionError("failed seed");
        } catch (Failure expected) {
            assert expected == failure;
        }
        assert visits.resume(null) == null;
        assert applied.size() == 2 && applied.get(1) == pending && visits.getAffected() == 1;
        assert probes.size() == 5 && visits.getStatusMessages().iterator().hasNext();
        visits.visit(probes.getFirst());
        visits.resume(null);
        assert applied.size() == 2;
        System.out.println("RF_RESULT flow-retry " + applied + " " + probes);

        var sky = foliage("flood-air", true, false).toBaseBlock();
        var water = foliage("flood-source", false, false);
        class Pool extends NullWorld {
            final Map<BlockVector3, BaseBlock> entries = new HashMap<>();
            @Override public int getMinY() { return -64; }
            @Override public int getMaxY() { return 319; }
            @Override public BaseBlock getFullBlock(BlockVector3 p) { return entries.getOrDefault(p, sky); }
            @Override public BlockState getBlock(BlockVector3 p) { return getFullBlock(p).toImmutableState(); }
            @Override public Mask createLiquidMask() { return p -> getBlock(p) == water; }
            @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 p, T state,
                    SideEffectSet effects) {
                entries.put(p, state.toBaseBlock());
                return true;
            }
        }
        for (boolean recursive : List.of(false, true)) {
            var pattern = new Samples();
            var pool = new Pool();
            pool.entries.put(center, water.toBaseBlock());
            try (var edit = api.newEditSession(pool)) {
                int count = edit.fillXZ(center, pattern, 1, Integer.MAX_VALUE, recursive);
                assert count == pattern.points.size() && count > 1 : pattern.points;
                System.out.println("RF_RESULT flow-fill " + recursive + " " + count + " " + pattern.points);
            }
        }
        try (var edit = api.newEditSession(new Pool())) {
            assert edit.fillXZ(center, water, 0, 1, false) == 1;
        }
        var limited = new Samples();
        try (var edit = api.newEditSessionBuilder().world(new Pool()).maxBlocks(2).build()) {
            try {
                edit.fillXZ(center, limited, 3, 3, true);
                throw new AssertionError("fill exceeded limit");
            } catch (MaxChangedBlocksException expected) {
                assert edit.size() == 2;
                System.out.println("RF_RESULT flow-limit " + edit.size() + " " + limited.points);
            }
        }

        var wet = new BooleanProperty("waterlogged", List.of(false, true));
        var fence = new BlockType("test:flood-fence") {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of("waterlogged", wet); }
        };
        var edge = center.add(1, 0, 0);
        for (boolean logged : List.of(false, true)) {
            var pool = new Pool();
            pool.entries.put(center, water.toBaseBlock());
            pool.entries.put(edge, fence.getDefaultState().with(wet, true).toBaseBlock());
            int changed;
            try (var edit = api.newEditSession(pool)) {
                changed = logged ? edit.drainArea(center, 2, true) : edit.drainArea(center, 2);
            }
            assert pool.getBlock(edge).getState(wet) != logged;
            assert changed == (logged ? 2 : 1) : changed;
            System.out.println("RF_RESULT flow-drain " + changed + " " + pool.getBlock(edge).getState(wet));
        }

        var pool = new Pool();
        pool.entries.put(edge, water.toBaseBlock());
        try (var edit = api.newEditSession(pool)) {
            int fixed = edit.fixLiquid(center, 1, water.getBlockType());
            Operations.completeBlindly(edit.commit());
            assert fixed > 0 && pool.getBlock(center) == water : fixed + " " + pool.entries;
            assert edit.getBlock(center.add(0, 1, 0)) != water;
            System.out.println("RF_RESULT flow-fix " + fixed + " " + edit.size());
        }
    }

    private static void hollow(WorldEdit api) throws Exception {
        var open = foliage("passable", true, false);
        var wall = foliage("wall", false, false);
        var origin = BlockVector3.ZERO;
        var calls = new ArrayList<String>();
        var marker = new IllegalStateException("hollow read");
        class Observed extends NullWorld {
            boolean fail;
            @Override public BlockState getBlock(BlockVector3 point) {
                calls.add("read:" + point);
                if (fail) throw marker;
                return open;
            }
            @Override public BaseBlock getFullBlock(BlockVector3 point) { return open.toBaseBlock(); }
        }
        var world = new Observed();
        var single = new CuboidRegion(origin, origin) {
            @Override public boolean contains(BlockVector3 point) {
                calls.add("contains:" + point);
                return super.contains(point);
            }
        };
        var pattern = new Samples();
        try (var edit = api.newEditSession(world)) {
            assert edit.hollowOutRegion(single, 0, pattern) == 0;
            assert pattern.points.isEmpty();
            System.out.println("RF_RESULT hollow-read " + calls);
            world.fail = true;
            try {
                edit.hollowOutRegion(single, 1, pattern);
                throw new AssertionError("Missing hollow read failure");
            } catch (IllegalStateException expected) {
                assert expected == marker;
            }
        }

        var box = new CuboidRegion(origin, BlockVector3.at(3, 2, 2));
        for (int thickness : List.of(1, 2)) {
            var storage = new Storage();
            for (var p : box) storage.values.put(p, wall.toBaseBlock());
            for (int x : List.of(-1, 0, 1)) storage.values.put(BlockVector3.at(x, 1, 1), open.toBaseBlock());
            try (var edit = api.newEditSession(storage)) {
                pattern.points.clear();
                int count = edit.hollowOutRegion(box, thickness, pattern);
                assert count == pattern.points.size() && count > 0;
                System.out.println("RF_RESULT hollow-" + thickness + " " + count + " " + pattern.points);
            }
        }

        var solid = new Storage();
        for (var p : box) solid.values.put(p, wall.toBaseBlock());
        try (var edit = api.newEditSessionBuilder().world(solid).maxBlocks(2).build()) {
            pattern.points.clear();
            try {
                edit.hollowOutRegion(box, 1, pattern);
                throw new AssertionError("Missing hollow limit");
            } catch (MaxChangedBlocksException expected) {
                assert pattern.points.size() == 3 && edit.size() == 2;
                System.out.println("RF_RESULT hollow-limit " + edit.size() + " " + pattern.points);
            }
        }
    }

    private static final class Samples implements Pattern {
        private final BaseBlock block = state("shell").toBaseBlock();
        private final List<String> points = new ArrayList<>();

        @Override public BaseBlock applyBlock(BlockVector3 point) {
            points.add(point.x() + "," + point.y() + "," + point.z());
            return block;
        }
    }

    @SuppressWarnings("deprecation")
    private static void layers(WorldEdit api) throws Exception {
        var calls = new ArrayList<BlockVector3>();
        var fallback = state("overlay").toBaseBlock();
        var plate = new Pattern() {
            @Override public BaseBlock applyBlock(BlockVector3 point) {
                calls.add(point);
                return fallback;
            }
        };
        var offset = new RegionOffset(null, point -> calls.add(point));
        assert offset.getOffset() == null;
        var delta = BlockVector3.at(-3, -1, 4);
        offset.setOffset(delta);
        assert offset.apply(A);
        try {
            offset.setOffset(null);
            throw new AssertionError("Missing offset rejection");
        } catch (NullPointerException expected) {
            assert offset.getOffset() == delta;
        }
        System.out.println("RF_RESULT layer-offset " + calls);
        calls.clear();

        var air = foliage("sky", true, false).toBaseBlock();
        var stone = BlockType.REGISTRY.get("stone").getDefaultState().toBaseBlock();
        var dirt = BlockType.REGISTRY.get("dirt").getDefaultState().toBaseBlock();
        var sand = BlockType.REGISTRY.get("sand").getDefaultState().toBaseBlock();
        var region = new CuboidRegion(BlockVector3.ZERO, BlockVector3.at(3, 4, 0));
        var storage = new Storage();
        for (int x = 0; x < 4; x++) {
            int height = switch (x) { case 0 -> 4; case 1 -> 3; case 2 -> 5; default -> -1; };
            for (int y = 0; y <= 5; y++) storage.values.put(BlockVector3.at(x, y, 0), y <= height ? stone : air);
        }
        try (var edit = api.newEditSession(storage)) {
            int count = edit.overlayCuboidBlocks(region, plate);
            assert count == 2 : calls;
            System.out.println("RF_RESULT layer-scan " + count + " " + calls);
        }
        storage.values.put(BlockVector3.at(0, 5, 0), air);
        try (var edit = api.newEditSessionBuilder().world(storage).maxBlocks(0).build()) {
            try {
                edit.overlayCuboidBlocks(region, dirt);
                throw new AssertionError("Missing layer limit");
            } catch (MaxChangedBlocksException expected) {
                assert expected.getBlockLimit() == 0;
            }
        }

        var column = new CuboidRegion(BlockVector3.ZERO, BlockVector3.at(0, 4, 0));
        storage.values.put(BlockVector3.ZERO, dirt);
        storage.values.put(BlockVector3.at(0, 2, 0), sand);
        int affected;
        try (var edit = api.newEditSession(storage)) {
            affected = edit.naturalizeCuboidBlocks(column);
        }
        var layers = new ArrayList<String>();
        for (var point : column) layers.add(storage.getBlock(point).getBlockType().id());
        System.out.println("RF_RESULT layer-soil " + affected + " " + layers);

        try (var edit = api.newEditSessionBuilder().world(storage).maxBlocks(1).build()) {
            var naturalizer = new Naturalizer(edit);
            assert naturalizer.isGround(BlockVector3.ZERO);
            assert !naturalizer.isGround(BlockVector3.at(0, 2, 0));
            assert naturalizer.apply(BlockVector3.at(0, 2, 0), 0);
            assert naturalizer.apply(BlockVector3.at(0, 1, 0), -1);
            try {
                naturalizer.apply(BlockVector3.ZERO, 1);
                throw new AssertionError("Missing naturalizer limit");
            } catch (MaxChangedBlocksException expected) {
                assert naturalizer.getAffected() == 1;
                System.out.println("RF_RESULT layer-limit " + naturalizer.getAffected() + " " + edit.size());
            }
        }
    }

    private static void shells(WorldEdit api) throws Exception {
        var low = BlockVector3.at(0, 4, 0);
        var box = new CuboidRegion(low, BlockVector3.at(2, 6, 2));
        var angled = new Polygonal2DRegion(null, List.of(
                BlockVector2.at(-1, 0), BlockVector2.at(3, 0),
                BlockVector2.at(2, 2), BlockVector2.at(0, 3)), 4, 6);
        var oval = new EllipsoidRegion(BlockVector3.at(0, 5, 0), Vector3.at(1.75, 1.5, 1.25));
        for (Region shape : List.of(box, angled, oval)) {
            var samples = new Samples();
            try (var edit = api.newEditSessionBuilder().world(new Storage()).build()) {
                int faces = edit.makeFaces(shape, samples);
                int middle = samples.points.size();
                int sides = edit.makeWalls(shape, samples);
                System.out.println("RF_RESULT shell-" + shape.getClass().getSimpleName() + " " + faces + ":" + sides
                        + ":" + middle + ":" + samples.points);
            }
        }

        var samples = new Samples();
        var custom = new ArbitraryShape(box) {
            @Override protected BaseBlock getMaterial(int x, int y, int z, BaseBlock fallback) {
                if (fallback != samples.block) throw new AssertionError("material identity");
                return y == 5 && x + z != 1 ? fallback : null;
            }
            boolean extentIsPreserved() { return extent == box && getExtent() == box; }
        };
        try (var edit = api.newEditSessionBuilder().world(new Storage()).build()) {
            int first = custom.generate(edit, samples, true);
            int afterFirst = samples.points.size();
            int second = custom.generate(edit, samples, true);
            int afterSecond = samples.points.size();
            int third = custom.generate(edit, samples, false);
            System.out.println("RF_RESULT shell-cache " + custom.extentIsPreserved() + ":" + first + ":" + second + ":" + third
                    + ":" + afterFirst + ":" + afterSecond + ":" + samples.points);
        }

        var marker = new IllegalStateException("probe");
        var failure = new RegionShape(box) {
            @Override protected BaseBlock getMaterial(int x, int y, int z, BaseBlock fallback) {
                if (x == 1 && y == 4 && z == 0) throw marker;
                return super.getMaterial(x, y, z, fallback);
            }
        };
        samples.points.clear();
        try (var edit = api.newEditSessionBuilder().world(new Storage()).maxBlocks(2).build()) {
            try {
                failure.generate(edit, samples, true);
                throw new AssertionError("missing pattern failure");
            } catch (IllegalStateException expected) {
                if (expected != marker) throw expected;
            }
            try {
                new RegionShape(box).generate(edit, samples, true);
                throw new AssertionError("missing write limit");
            } catch (MaxChangedBlocksException expected) {
                System.out.println("RF_RESULT shell-failure " + edit.size() + ":" + samples.points);
            }
        }
    }

    private static void paths(WorldEdit api) throws Exception {
        var start = BlockVector3.at(-3, 1, 2);
        var end = BlockVector3.at(3, 2, -1);
        var points = new ArrayList<BlockVector3>();
        var pattern = new Pattern() {
            private final BaseBlock block = state("path").toBaseBlock();
            @Override public BaseBlock applyBlock(BlockVector3 point) {
                points.add(point);
                return block;
            }
        };
        try (var edit = api.newEditSession(new Storage())) {
            assert edit.drawLine(pattern, List.of(start), 0, true) == 0;
            int reversed = edit.drawLine(pattern, end, start, 0, true);
            assert points.size() == 7 : points;
            int same = edit.drawLine(pattern, start, start, 0, true);
            System.out.println("RF_RESULT line " + List.of(reversed, same) + " " + points);
            points.clear();
            var nodes = List.of(start, BlockVector3.at(0, 0, 0), end, start);
            int tube = edit.drawLine(pattern, nodes, 1.1, false);
            assert !points.isEmpty();
            System.out.println("RF_RESULT polyline " + tube + " " + points);
            points.clear();
            int curve = edit.drawSpline(pattern, nodes, 0.2, -0.4, 0.3, 4., 0., true);
            assert !points.isEmpty();
            System.out.println("RF_RESULT spline " + curve + " " + points);
            points.clear();
        }
        try (var edit = api.newEditSessionBuilder().world(new Storage()).maxBlocks(3).build()) {
            try {
                edit.drawLine(pattern, start, end, 0, true);
                throw new AssertionError("Missing path limit");
            } catch (MaxChangedBlocksException expected) {
                assert expected.getBlockLimit() == 3 && points.size() == 4 : points;
                System.out.println("RF_RESULT path-limit " + edit.size() + " " + points);
            }
        }
    }

    private static void shapes(WorldEdit api) throws Exception {
        var origin = BlockVector3.ZERO;
        var points = new ArrayList<BlockVector3>();
        var pattern = new Pattern() {
            private final BaseBlock block = state("shape").toBaseBlock();
            @Override public BaseBlock applyBlock(BlockVector3 point) {
                points.add(point);
                return block;
            }
        };
        var store = new Storage();
        try (var edit = api.newEditSession(store)) {
            int sphere = edit.makeSphere(origin, pattern, 5, true);
            assert points.size() > 512;
            int shell = edit.makeSphere(origin, pattern, 2, 1.5, 3, false);
            int flat = edit.makeSphere(origin, pattern, -0.5, 1, 0, true);
            System.out.println("RF_RESULT ellipsoid " + List.of(sphere, shell, flat) + " " + points);
            points.clear();

            assert edit.makeCylinder(null, null, 23, 0, true) == 0;
            int bottom = edit.makeCylinder(A, pattern, 1, -3, true);
            assert points.stream().allMatch(p -> p.y() >= A.y() && p.y() < A.y() + 3);
            int top = edit.makeCylinder(B, pattern, 2, 3, 4, false);
            int rows = points.size();
            assert rows > 0;
            edit.makeCylinder(origin, pattern, 1, Integer.MIN_VALUE, true);
            assert points.size() == rows;
            System.out.println("RF_RESULT cylinder " + List.of(bottom, top) + " " + points);
            points.clear();

            edit.makeCone(origin, pattern, 0, 1, 4, true, 1);
            assert points.isEmpty();
            int cone = edit.makeCone(origin, pattern, 3, 2, -4, false, 0.6);
            assert points.size() == 36;
            int pyramid = edit.makePyramid(origin, pattern, 4, false);
            assert points.size() == 100;
            System.out.println("RF_RESULT layers " + List.of(cone, pyramid) + " " + points);
            points.clear();
        }
        try (var edit = api.newEditSessionBuilder().world(new Storage()).maxBlocks(3).build()) {
            try {
                edit.makePyramid(origin, pattern, 6, true);
                throw new AssertionError("Missing shape limit");
            } catch (MaxChangedBlocksException expected) {
                assert expected.getBlockLimit() == 3 && points.size() == 4;
                System.out.println("RF_RESULT shape-limit " + edit.size() + " " + points);
            }
        }
    }

    private static final class Messages {
        private static TranslationManager manager;

        static Object get() throws java.io.IOException {
            if (manager == null) {
                Path root = Path.of("translations");
                manager = new TranslationManager(new ArchiveUnpacker(root.resolve("archives")), root::resolve);
            }
            return manager;
        }
    }

    @SuppressWarnings("deprecation")
    private static void brushes(WorldEdit api, Platform platform) throws Exception {
        var storage = new Storage();
        var session = new LocalSession();
        var item = new ItemType("test:brush") {
            @Override public boolean hasBlockType() { return false; }
        };
        var tool = session.getBrushTool(item);
        assert tool == session.getBrushTool(item) && tool == session.getBrush(item);
        assert tool.getBrush() instanceof SphereBrush && tool.getSize() == 1 && tool.getMaterial() == null;
        var ranges = new ArrayList<Integer>();
        for (int input : new int[] { -1, 0, 31, 500, 501, Integer.MAX_VALUE, Integer.MIN_VALUE }) {
            tool.setRange(input);
            ranges.add(tool.getRange());
        }
        assert ranges.equals(List.of(500, 0, 31, 500, 500, 500, 500));
        var origin = BlockVector3.at(0, 33, -3);
        var target = new Location[] { new Location(storage, 0.75, 33.5, -2.25) };
        var calls = new ArrayList<String>();
        var bag = new BlockBag() {
            @Override public void fetchBlock(BlockState state) { throw new AssertionError(); }
            @Override public void storeBlock(BlockState state, int amount) { throw new AssertionError(); }
            @Override public void flushChanges() { calls.add("flush"); }
            @Override public void addSourcePosition(Location pos) { throw new AssertionError(); }
            @Override public void addSingleSourcePosition(Location pos) { throw new AssertionError(); }
        };
        Mask stop = p -> false;
        var actor = (Player) Proxy.newProxyInstance(Player.class.getClassLoader(), new Class<?>[]{Player.class},
            (self, method, params) -> switch (method.getName()) {
                case "getExtent", "getWorld" -> storage;
                case "isPlayer" -> true;
                case "hasPermission" -> params[0].equals("test.custom");
                case "getInventoryBlockBag" -> bag;
                case "printError" -> { calls.add("error"); yield null; }
                case "getBlockTrace" -> {
                    assert params.length == 3 && params[0].equals(23) && params[1].equals(true) && params[2] == stop;
                    calls.add("trace");
                    yield target[0];
                }
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        assert !tool.canUse(actor);
        var fill = state("brush-fill");
        tool.setSize(1.25);
        tool.setRange(23);
        tool.setTraceMask(stop);
        tool.setFill(fill);
        tool.setMask(p -> p.y() == 33);
        session.setMask(p -> p.x() == 0);
        Brush custom = (edit, at, material, radius) -> {
            assert at.equals(origin) && radius == 1.25 && material == fill;
            assert edit.getMask() instanceof MaskIntersection;
            calls.add("build");
            edit.setBlock(at, material);
            edit.setBlock(at.add(1, 0, 0), material);
            edit.setBlock(at.add(0, 1, 0), material);
        };
        assert session.forceBrush(item, custom, "test.custom") == tool && tool.canUse(actor);
        assert tool.getBrush() == custom && tool.getTraceMask() == stop && tool.getMaterial() == fill;
        System.out.println("RF_RESULT brush-bind " + ranges + " " + tool.getRange() + " " + tool.getSize());
        assert tool.actPrimary(platform, api.getConfiguration(), actor, session);
        assert storage.values.keySet().equals(Set.of(origin)) && storage.getBlock(origin).equals(fill);
        assert session.undo(null, actor) != null && storage.getBlock(origin).equals(storage.initial.toImmutableState());
        assert calls.equals(List.of("trace", "build"));
        System.out.println("RF_RESULT brush-masks " + calls + " " + origin);

        calls.clear();
        session.setUseInventory(true);
        session.setMask(new MaskIntersection(p -> true));
        session.forceBrush(item, (edit, at, material, radius) -> {
            assert edit.getMask() == session.getMask();
            throw new MaxChangedBlocksException(1);
        }, "test.custom");
        assert tool.actPrimary(platform, api.getConfiguration(), actor, session);
        var failure = new IllegalStateException("brush");
        session.forceBrush(item, (edit, at, material, radius) -> { throw failure; }, "test.custom");
        try {
            tool.actPrimary(platform, api.getConfiguration(), actor, session);
            throw new AssertionError("Brush failure lost");
        } catch (IllegalStateException expected) {
            assert expected == failure;
        }
        target[0] = null;
        assert tool.actPrimary(platform, api.getConfiguration(), actor, session);
        assert calls.equals(List.of("trace", "error", "flush", "trace", "flush", "trace", "error")) : calls;
        session.setTool(item, null);
        assert session.getBrush(item) == null && session.forceBrush(item, custom, "test.custom") != tool;
        System.out.println("RF_RESULT brush-errors " + calls);

        var counts = new ArrayList<Integer>();
        for (var shape : List.<Brush>of(new SphereBrush(), new HollowSphereBrush(),
                new CylinderBrush(3), new HollowCylinderBrush(3))) {
            var store = new Storage();
            try (var edit = api.newEditSessionBuilder().world(store).build()) {
                shape.build(edit, origin, fill, 2);
            }
            counts.add(store.values.size());
            assert store.values.values().stream().allMatch(block -> block.toImmutableState().equals(fill));
        }
        assert counts.get(0) > counts.get(1) && counts.get(1) > 0
            && counts.get(2) > counts.get(3) && counts.get(3) > 0 : counts;
        System.out.println("RF_RESULT brush-shapes " + counts);

        var clipboard = new BlockArrayClipboard(new CuboidRegion(BlockVector3.ZERO, BlockVector3.at(2, 0, 0)));
        clipboard.setOrigin(BlockVector3.ZERO);
        for (int x = 0; x < 3; x++) clipboard.setBlock(BlockVector3.at(x, 0, 0), fill);
        var holder = new ClipboardHolder(clipboard);
        var pasted = new Storage();
        try (var edit = api.newEditSessionBuilder().world(pasted).build()) {
            new ClipboardBrush(holder, false, false, false, false, false, p -> p.x() != 1)
                .build(edit, origin, null, 0);
            new ClipboardBrush(holder, false, true).build(edit, origin.add(0, 2, 0), null, 0);
        }
        assert pasted.values.keySet().equals(Set.of(origin.add(-1, 0, 0), origin.add(1, 0, 0),
            origin.add(0, 2, 0), origin.add(1, 2, 0), origin.add(2, 2, 0))) : pasted.values;
        System.out.println("RF_RESULT brush-paste " + pasted.values.keySet().stream().map(Object::toString).sorted().toList());
    }

    private static void distribution(WorldEdit api) throws Exception {
        var store = new Storage();
        var property = new BooleanProperty("on", List.of(false, true));
        var type = new BlockType("test:switch") {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of("on", property); }
        };
        var first = type.getDefaultState();
        var second = first.with(property, !first.getState(property));
        var next = A.add(1, 0, 0);
        var last = A.add(2, 0, 0);
        store.values.put(A, first.toBaseBlock());
        store.values.put(next, second.toBaseBlock());
        store.values.put(last, second.toBaseBlock());
        var region = new CuboidRegion(A, last);
        try (var edit = api.newEditSession(store)) {
            var merged = edit.getBlockDistribution(region, false);
            assert merged.size() == 1 && merged.getFirst().getAmount() == 3;
            assert merged.getFirst().getID() == first;
            var split = edit.getBlockDistribution(region, null, true);
            assert split.size() == 2 && split.getFirst().getID() == second;
            assert split.getFirst().getAmount() == 2 && split.getLast().getAmount() == 1;
            var filtered = edit.getBlockDistribution(region, p -> !last.equals(p), true);
            assert filtered.size() == 2 && filtered.getFirst().getID() == second;
            System.out.println("RF_RESULT distribution " + split.stream().map(Countable::getAmount).toList());
        }

        var counter = new BlockDistributionCounter(store, true);
        assert counter.apply(A) && counter.apply(next);
        var rows = counter.getDistribution();
        assert rows.getFirst().getID() == second;
        assert counter.getDistribution() == rows && rows.getFirst().getID() == first;
        var local = new LocalSession();
        assert local.getLastDistribution() == null;
        local.setLastDistribution(rows);
        var view = local.getLastDistribution();
        try {
            view.clear();
            throw new AssertionError("Writable session distribution");
        } catch (UnsupportedOperationException expected) {
            assert view.getFirst() == rows.getFirst();
        }
        var shared = rows.getFirst();
        shared.setID(second);
        shared.setAmount(Integer.MAX_VALUE);
        assert counter.apply(A);
        assert shared.getAmount() == Integer.MIN_VALUE && shared.getID() == second;
        shared.decrement();
        assert shared.getAmount() == Integer.MAX_VALUE;
        var comparisons = new ArrayList<Integer>();
        var extra = new Countable<BlockState>(first, 0) {
            @Override public int compareTo(Countable<BlockState> other) {
                comparisons.add(other.getAmount());
                return super.compareTo(other);
            }
        };
        rows.add(extra);
        assert counter.getDistribution().getLast() == extra;
        assert !comparisons.isEmpty() && view.getLast() == extra;
        rows.clear();
        assert counter.apply(A) && counter.getDistribution().isEmpty();
        local.setLastDistribution(null);
        assert local.getLastDistribution() == null && view.isEmpty();
        System.out.println("RF_RESULT row-alias " + comparisons + " " + shared.getAmount());
    }

    private static void terrain(WorldEdit api) throws Exception {
        var origin = BlockVector3.ZERO;
        var store = new Storage();
        var air = BlockType.REGISTRY.get("air").getDefaultState();
        var stone = new BlockType("minecraft:stone").getDefaultState();
        store.values.put(origin, stone.toBaseBlock());
        store.values.put(origin.add(0, 1, 0), air.toBaseBlock());
        var visits = new ArrayList<Integer>();
        try (var edit = api.newEditSession(store)) {
            int top = edit.getHighestTerrainBlock(0, 0, 0, 1);
            assert top == (air.getBlockType().getMaterial().isSolid() ? 1 : 0);
            trace.add("terrain-material:" + top);
            assert edit.getHighestTerrainBlock(0, 0, 1, -1, p -> {
                throw new AssertionError("Visited empty height range");
            }) == 1;
            assert edit.getHighestTerrainBlock(1, -1, -3, 3, point -> {
                assert point.x() == 1 && point.z() == -1;
                visits.add(point.y());
                return point.y() == -1;
            }) == -1;
            assert visits.equals(List.of(3, 2, 1, 0, -1));
            assert edit.getHighestTerrainBlock(0, 0, 1, 4, p -> false) == 1;
            assert edit.removeAbove(B, 2, 5) == 9;
            assert edit.removeBelow(A, 1, 4) == 1;
            assert edit.removeNear(origin, point -> point.x() == 1, 2) == 9;
            try {
                edit.removeBelow(A, 0, 0);
                throw new AssertionError("Missing size validation");
            } catch (IllegalArgumentException expected) {
                assert expected.getMessage().equals("apothem >= 1");
            }
            try {
                edit.removeAbove(A, 1, -1);
                throw new AssertionError("Missing height validation");
            } catch (IllegalArgumentException expected) {
                assert expected.getMessage().equals("height >= 1");
            }
        }
        assert store.values.size() == 21;
        assert store.getBlock(A) == air && store.getBlock(B) == air && store.getBlock(origin) == stone;
        assert store.getBlock(origin.add(1, -1, 1)) == air;
        System.out.println("RF_RESULT terrain " + visits + " " + trace);
        trace.clear();
        try (var edit = api.newEditSession(store)) {
            assert edit.moveCuboidRegion(new CuboidRegion(origin, origin), BlockVector3.UNIT_Z, 2, true, air) == 1;
        }
        assert store.getBlock(origin) == air && store.getBlock(origin.add(0, 0, 2)) == stone;
        System.out.println("RF_RESULT cuboid-move " + trace);
    }

    @SuppressWarnings("deprecation")
    private static void batching(WorldEdit api) throws Exception {
        try (var empty = api.newEditSessionBuilder().build()) {
            empty.setBatchingChunks(false);
            empty.setFastMode(false);
            assert !empty.hasFastMode() && !empty.isBatchingChunks();
            try {
                empty.setBatchingChunks(true);
                throw new AssertionError("Missing destination");
            } catch (UnsupportedOperationException expected) {
                assert "Chunk batching not supported by this session.".equals(expected.getMessage());
            }
        }
        var first = state("chunk-a");
        var second = state("chunk-b");
        var store = new Storage();
        var chunks = new ChunkBatchingExtent(store, false);
        assert !chunks.commitRequired();
        assert chunks.setBlock(A, first) && store.getBlock(A) == first;
        chunks.setEnabled(true);
        assert chunks.setBlock(B, first) && chunks.setBlock(A, second);
        assert chunks.setBlock(B, second) && chunks.getBlock(B) == second;
        assert chunks.setBlock(A.withX(17), first);
        store.fail = true;
        try {
            Operations.complete(chunks.commit());
            throw new AssertionError("Missing flush failure");
        } catch (Failure expected) {
            assert expected == store.failure && chunks.getBlock(A) == second;
        }
        store.fail = false;
        Operations.complete(chunks.commit());
        assert store.values.size() == 3 && store.getBlock(B) == second;
        assert store.getBlock(A) == second;
        System.out.println("RF_RESULT chunk-retry " + trace);
        trace.clear();

        var destination = new Storage();
        try (var edit = api.newEditSession(destination)) {
            edit.setFastMode(false);
            assert edit.getSideEffectApplier() == SideEffectSet.none();
            assert edit.hasFastMode() == !SideEffectSet.none().doesApplyAny();
            edit.setFastMode(true);
            assert !edit.hasFastMode() && edit.getSideEffectApplier() == SideEffectSet.defaults();
            assert !edit.isBatchingChunks();
            edit.setBatchingChunks(true);
            assert edit.isBatchingChunks() && edit.isBufferingEnabled();
            assert edit.setBlock(B, first) && edit.setBlock(A, second) && edit.setBlock(B, second);
            assert edit.getBlockWithBuffer(B) == second && destination.values.isEmpty();
            edit.setBatchingChunks(false);
            assert !edit.isBatchingChunks() && destination.values.size() == 2;
            assert destination.getBlock(B) == second;
            edit.setBatchingChunks(true);
            assert edit.setBlock(A, first);
            edit.disableBuffering();
            assert !edit.isBatchingChunks() && !edit.isBufferingEnabled();
            assert destination.getBlock(A) == first;
        }
        System.out.println("RF_RESULT chunk-order " + trace);
    }

    @SuppressWarnings("deprecation")
    private static void reorder(WorldEdit api) throws Exception {
        var air = BlockType.REGISTRY.get("air").getDefaultState();
        var stone = BlockType.REGISTRY.get("stone").getDefaultState();
        var sand = BlockType.REGISTRY.get("sand").getDefaultState();
        var torch = BlockType.REGISTRY.get("torch").getDefaultState();
        var cactus = BlockType.REGISTRY.get("cactus").getDefaultState();
        var store = new Storage();
        var queue = new MultiStageReorder(store);
        var third = B.add(1, 0, 0);
        var fourth = B.add(2, 0, 0);
        assert queue.isEnabled() && queue.commitRequired();
        assert queue.setBlock(A, cactus);
        assert queue.setBlock(B, sand);
        assert queue.setBlock(third, torch);
        assert queue.setBlock(fourth, stone);
        assert queue.getBlock(A) == cactus && store.values.isEmpty();
        Operations.complete(queue.commitBefore());
        assert store.getBlock(A) == cactus && store.getBlock(B) == sand;
        System.out.println("RF_RESULT multi-place " + trace);

        trace.clear();
        assert queue.setBlock(A, stone);
        assert queue.setBlock(B, air);
        assert queue.setBlock(third, cactus);
        var pending = queue.commitBefore();
        var run = new RunContext();
        assert pending.resume(run) == pending && store.getBlock(A) == air;
        store.fail = true;
        try {
            pending.resume(run);
            throw new AssertionError("expected removal to fail");
        } catch (Failure expected) {
            assert expected == store.failure;
        }
        store.fail = false;
        Operations.complete(pending);
        assert store.getBlock(A) == stone && store.getBlock(B) == air && store.getBlock(third) == cactus;
        queue.setEnabled(false);
        assert queue.commitBefore() == null && queue.setBlock(A, torch);
        assert store.getBlock(A) == torch;
        System.out.println("RF_RESULT multi-clear-retry " + trace);

        trace.clear();
        var local = new LocalSession();
        assert local.getReorderMode() == EditSession.ReorderMode.FAST;
        local.setReorderMode(EditSession.ReorderMode.MULTI_STAGE);
        assert local.getReorderMode().getDisplayName().equals("multi");
        try (var edit = api.newEditSessionBuilder().build()) {
            assert edit.isQueueEnabled() && !edit.isBufferingEnabled();
            edit.setReorderMode(EditSession.ReorderMode.FAST);
            assert edit.getReorderMode() == local.getReorderMode();
            edit.disableQueue();
            assert edit.getReorderMode() == EditSession.ReorderMode.NONE;
        }
        var destination = new Storage();
        try (var edit = api.newEditSession(destination)) {
            assert edit.getReorderMode() == EditSession.ReorderMode.FAST && !edit.isQueueEnabled();
            edit.enableQueue();
            assert edit.isQueueEnabled() && !edit.isBufferingEnabled();
            assert edit.setBlock(B, sand) && edit.setBlock(A, torch);
            assert destination.values.isEmpty() && edit.getBlockWithBuffer(A) == torch;
            edit.setReorderMode(EditSession.ReorderMode.MULTI_STAGE);
            assert destination.getBlock(A) == torch && destination.getBlock(B) == sand;
            edit.setBatchingChunks(true);
            assert edit.isQueueEnabled() && edit.isBufferingEnabled();
            assert edit.setBlock(A, stone);
            edit.disableBuffering();
            assert !edit.isQueueEnabled() && !edit.isBufferingEnabled();
            assert destination.getBlock(A) == stone;
        }
        System.out.println("RF_RESULT multi-modes " + trace);
    }

    private static void generation(WorldEdit api) throws Exception {
        var store = new Storage();
        var type = new TreeType("minecraft:oak");
        TreeType.REGISTRY.clear();
        TreeType.REGISTRY.register(type.id(), type);
        try (var edit = api.newEditSession(store)) {
            assert !store.generateTree(type, edit, A);
            assert !store.generateStructure(new StructureType("minecraft:village"), edit, A);
            assert !store.generateFeature(new ConfiguredFeatureType("minecraft:oak"), edit, A);
            assert WorldEditTreeGeneration.handleWorldEditTrees(store, type, edit, A) == null;
            assert WorldEditTreeGeneration.handleWorldEditTrees(store, new TreeType("worldedit:pine"), edit, A) == null;
            assert !WorldEditTreeGeneration.handleWorldEditTrees(store, WorldEditTreeTypes.RANDOM, edit, A);
            System.out.println("RF_RESULT generation delegates " + edit.size());
        }
        // A detached registry has no server material for air. Supply the
        // platform's air flag without replacing the shared registry entry.
        var air = new BlockType("test:empty") {
            @Override public BlockMaterial getMaterial() {
                return new PassthroughBlockMaterial(super.getMaterial()) {
                    @Override public boolean isAir() { return true; }
                };
            }
        }.getDefaultState().toBaseBlock();
        var stone = BlockType.REGISTRY.get("stone").getDefaultState().toBaseBlock();
        store.values.put(A, air);
        store.values.put(A.add(0, 1, 0), stone);
        try (var edit = api.newEditSession(store)) {
            assert WorldEditTreeGeneration.handleWorldEditTrees(store, WorldEditTreeTypes.PINE, edit, A);
        }
        assert store.getBlock(A).getBlockType().id().equals("minecraft:oak_log") : trace;
        assert store.getFullBlock(A.add(0, 1, 0)) == stone && store.values.size() == 2;
        System.out.println("RF_RESULT generation blocked " + store.values.size());
        store.values.put(A, air);
        try (var edit = api.newEditSession(store)) {
            edit.setMask(point -> false);
            assert WorldEditTreeGeneration.handleWorldEditTrees(store, WorldEditTreeTypes.PINE, edit, A);
            assert edit.size() == 0;
            System.out.println("RF_RESULT generation masked " + edit.size());
        }
        store.values.put(A.add(0, 1, 0), air);
        try (var edit = api.newEditSessionBuilder().world(store).maxBlocks(1).build()) {
            try {
                WorldEditTreeGeneration.handleWorldEditTrees(store, WorldEditTreeTypes.PINE, edit, A);
                throw new AssertionError("missing pine limit");
            } catch (MaxChangedBlocksException expected) {
                System.out.println("RF_RESULT generation limited " + edit.size());
            }
        }
        assert store.getBlock(A).getBlockType().id().equals("minecraft:oak_log") : trace;
        assert store.getFullBlock(A.add(0, 1, 0)) == air;
    }

    private static BlockState foliage(String name, boolean air, boolean replaceable) {
        return new BlockType("test:" + name) {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of(); }
            @Override public BlockMaterial getMaterial() {
                return new PassthroughBlockMaterial(super.getMaterial()) {
                    @Override public boolean isSolid() { return !air && !replaceable; }
                    @Override public boolean isAir() { return air; }
                    @Override public boolean isReplacedDuringPlacement() { return replaceable; }
                };
            }
        }.getDefaultState();
    }

    @SuppressWarnings("deprecation")
    private static final class Grove extends NullWorld {
        private final BlockState sky = foliage("sky", true, false);
        private BlockState soil = foliage("soil", false, false);
        private final ArrayList<String> calls = new ArrayList<>();
        private int writes;
        private int success = 1;

        @Override public BlockState getBlock(BlockVector3 point) { return point.y() > 3 ? sky : soil; }
        @Override public BaseBlock getFullBlock(BlockVector3 point) { return getBlock(point).toBaseBlock(); }
        @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 point, B block, SideEffectSet effects) {
            writes++;
            soil = block.toImmutableState();
            return true;
        }
        @Override public boolean generateTree(TreeType type, EditSession edit, BlockVector3 point) {
            calls.add(type.id() + "@" + point.y());
            return calls.size() == success;
        }
        @Override public boolean generateTree(TreeGenerator.TreeType type, EditSession edit, BlockVector3 point) {
            calls.add(type.name() + "@" + point.y());
            return true;
        }
    }

    @SuppressWarnings("deprecation")
    private static void forest(WorldEdit api) throws Exception {
        var primary = new java.util.TreeSet<String>();
        for (var tree : TreeGenerator.TreeType.values()) {
            for (var key : tree.lookupKeys) assert TreeGenerator.lookup(key.toUpperCase(java.util.Locale.ROOT)) == tree;
            primary.add(tree.getName() + "=" + tree.lookupKeys.getFirst());
        }
        assert TreeGenerator.lookup("missing") == null;
        try {
            TreeGenerator.TreeType.getAliases().remove("oak");
            throw new AssertionError("mutable aliases");
        } catch (UnsupportedOperationException expected) {
            assert TreeGenerator.TreeType.getPrimaryAliases().size() == primary.size();
        }
        System.out.println("RF_RESULT aliases " + primary + " " + new java.util.TreeSet<>(TreeGenerator.TreeType.getAliases()));

        var grove = new Grove();
        var origin = BlockVector3.at(-5, 3, 2);
        var high = origin.add(0, 2, 0);
        var region = new CuboidRegion(grove, origin, high);
        var tree = new TreeType("test:tree");
        try (var edit = api.newEditSession(grove)) {
            grove.success = 3;
            assert edit.makeForest(region, 1, tree) == 1;
            assert grove.calls.equals(List.of("test:tree@4", "test:tree@4", "test:tree@4"));
            System.out.println("RF_RESULT third-attempt " + grove.calls);
            grove.success = 11;
            grove.calls.clear();
            assert edit.makeForest(origin, 0, 1, tree) == 0 && grove.calls.size() == 10;
            System.out.println("RF_RESULT forest-retries " + grove.calls.size());
            grove.calls.clear();
            assert edit.makeForest(region, 1, TreeGenerator.TreeType.SHORT_JUNGLE) == 1;
            assert edit.makeForest(origin, 0, 1, TreeGenerator.TreeType.CHORUS_PLANT) == 1;
            assert grove.calls.equals(List.of("SMALL_JUNGLE@4", "CHORUS_PLANT@3"));
            System.out.println("RF_RESULT old-tree " + grove.calls);
            grove.calls.clear();
            assert edit.makeForest(new CuboidRegion(grove, origin.withY(1), origin.withY(2)), 1, tree) == 0;
            try {
                edit.makeForest(region, Double.NaN, tree);
                throw new AssertionError("invalid density");
            } catch (IllegalArgumentException expected) {
                assert grove.calls.isEmpty();
                System.out.println("RF_RESULT forest-density " + expected.getMessage());
            }
        }

        var visits = new ArrayList<String>();
        var layer = new LayerFunction() {
            @Override public boolean isGround(BlockVector3 point) {
                visits.add("test" + point.y());
                return point.y() <= 3;
            }
            @Override public boolean apply(BlockVector3 point, int depth) {
                visits.add(point.y() + "/" + depth);
                return depth < 1;
            }
        };
        var visitor = new LayerVisitor(region, 0, 4, layer);
        visitor.setMask(column -> false);
        Operations.complete(visitor);
        assert visits.isEmpty();
        visitor.setMask(column -> true);
        Operations.complete(visitor);
        assert visits.equals(List.of("test5", "test4", "test3", "3/0", "2/1"));
        System.out.println("RF_RESULT layer-order " + visits);
    }

    // A separate diagnostic intentionally has different outcomes. Keep it
    // outside the equal-output comparison. See the compatibility note.
    @SuppressWarnings("deprecation")
    private static void replacementBoundary(WorldEdit api) throws Exception {
        var grove = new Grove();
        grove.soil = foliage("grass", false, true);
        try (var edit = api.newEditSession(grove)) {
            edit.setMask(point -> false);
            var generator = new com.sk89q.worldedit.function.generator.ForestGenerator(
                edit, TreeGenerator.TreeType.TREE);
            boolean generated = generator.apply(BlockVector3.at(3, 3, 3));
            System.out.println("RF_FOREST_MASK " + generated + " writes=" + grove.writes
                + " callbacks=" + grove.calls.size() + " tracked=" + edit.size() + " " + grove.soil.getBlockType().id());
        }
    }

    private static void gardens(WorldEdit api, Platform platform) throws Exception {
        var point = BlockVector3.at(-3, 12, 4);
        var store = new Storage();
        var grove = new Grove();
        var oak = new TreeType("minecraft:oak");
        var tool = new TreePlanter(oak);
        var actor = player(store, null);
        var local = new LocalSession();
        local.setWorldOverride(store);
        assert tool.actPrimary(platform, platform.getConfiguration(), actor, local,
            new Location(grove, 2, 3, -5), null);
        assert grove.calls.equals(List.of("minecraft:oak@4")) && local.getWorldOverride() == store;
        System.out.println("RF_RESULT tree tool " + grove.calls);

        var feature = new ConfiguredFeatureType("test:flower");
        var receiver = new NullWorld() {
            @Override public boolean generateFeature(ConfiguredFeatureType type, EditSession edit, BlockVector3 at) {
                assert type == feature && edit.getWorld() == this && at == point;
                return true;
            }
        };
        try (var edit = api.newEditSession(receiver)) {
            assert new FeatureGenerator(edit, feature).apply(point);
            System.out.println("RF_RESULT feature " + feature.id());
        }

        var above = point.add(0, 1, 0);
        var grass = BlockType.REGISTRY.get("grass_block").getDefaultState();
        var air = foliage("sky", true, false);
        var stone = BlockType.REGISTRY.get("stone").getDefaultState();
        store.values.put(point, grass.toBaseBlock());
        store.values.put(above, air.toBaseBlock());
        for (var step : new int[][] {{1,0}, {0,1}, {-1,0}, {0,-1}}) {
            store.values.put(above.add(step[0], 0, step[1]), stone.toBaseBlock());
        }
        try (var edit = api.newEditSession(store)) {
            edit.setMask(position -> false);
            var flowers = new FloraGenerator(edit);
            assert !flowers.isBiomeAware();
            flowers.setBiomeAware(false);
            try {
                flowers.setBiomeAware(true);
                throw new AssertionError("Unsupported biome-aware flag accepted");
            } catch (IllegalArgumentException expected) {
                System.out.println("RF_RESULT flora flag " + expected.getMessage());
            }
            assert flowers.apply(point);
            assert !flowers.apply(above.add(1, 0, 0));
            var plants = new GardenPatchGenerator(edit);
            assert plants.getPlant() == GardenPatchGenerator.getPumpkinPattern();
            plants.setPlant(stone);
            assert plants.getPlant() == stone && plants.apply(point);
            assert edit.size() == 0 && plants.getAffected() == 0;
            System.out.println("RF_RESULT garden mask " + edit.size());
        }

        try (var edit = api.newEditSessionBuilder().world(store).maxBlocks(0).build()) {
            try {
                new GardenPatchGenerator(edit).apply(above);
                throw new AssertionError("Garden ignored zero limit");
            } catch (MaxChangedBlocksException expected) {
                System.out.println("RF_RESULT garden limit " + expected.getBlockLimit() + " " + edit.size());
            }
        }
        try (var edit = api.newEditSession(store)) {
            var plants = new GardenPatchGenerator(edit);
            assert plants.apply(above);
            assert plants.getAffected() == 0;
            assert edit.makePumpkinPatches(above.add(1, 0, 0), 0) == 0;
        }
        var leaves = store.getBlock(above);
        assert leaves.getBlockType().id().equals("minecraft:oak_leaves");
        assert Boolean.TRUE.equals(leaves.getState(leaves.getBlockType().getProperty("persistent")));
        System.out.println("RF_RESULT garden leaves " + leaves.getBlockType().id() + " persistent");
    }

    @SuppressWarnings("deprecation")
    private static void factories(WorldEdit api) throws Exception {
        var center = BlockVector3.at(-5, 7, 3);
        var factories = List.<RegionFactory>of(new CuboidRegionFactory(), new CylinderRegionFactory(5.75),
                new FixedHeightCuboidRegionFactory(8, -1), new FixedHeightCylinderRegionFactory(-2, 8),
                new SphereRegionFactory());
        for (var factory : factories) {
            var shape = factory.createCenteredAt(center, 2.75);
            System.out.println("RF_RESULT factory-shape " + factory.getClass().getSimpleName() + " "
                    + shape.getMinimumPoint() + " " + shape.getMaximumPoint() + " " + shape.getVolume()
                    + " " + shape.contains(center.add(2, 0, 1)));
        }
        assert new CuboidRegionFactory().createCenteredAt(center, -0.5).getVolume() == 1;
        var special = new CylinderRegionFactory(Double.NaN).createCenteredAt(center, 2);
        assert special.getMinimumPoint().y() == center.y();
        try {
            new CuboidRegionFactory().createCenteredAt(center, -1);
            throw new AssertionError("negative apothem");
        } catch (IllegalArgumentException expected) {
            assert expected.getMessage() != null;
        }
        var limits = PermissiveSelectorLimits.getInstance();
        assert limits == PermissiveSelectorLimits.getInstance();
        System.out.println("RF_RESULT factory-limits " + limits.getPolygonVertexLimit() + " " + limits.getPolyhedronVertexLimit());

        var base = new CuboidRegion(center, center.add(2, 1, 1));
        var mirror = new ScaleAndTranslateTransform(Vector3.at(0.5, -0.5, 2.5), Vector3.at(-1, 1.5, 3));
        var view = new TransformRegion(base, mirror);
        assert view.getRegion() == base && view.getTransform() == mirror && view.getVolume() == base.getVolume();
        System.out.println("RF_RESULT factory-transform " + view.getMinimumPoint() + " " + view.getMaximumPoint()
                + " " + view.getWidth() + ":" + view.getHeight() + ":" + view.getLength() + " " + view.getCenter()
                + " " + view.contains(BlockVector3.at(5, 11, 12)) + " " + view.polygonize(4));
        var it = view.iterator();
        var first = it.next();
        view.setTransform(new com.sk89q.worldedit.math.transform.Identity());
        assert it.hasNext();
        var second = it.next();
        assert view.contains(center);
        System.out.println("RF_RESULT factory-iteration " + first + " " + second);
        var errors = new ArrayList<String>();
        for (int i = 0; i < 3; i++) {
            try {
                if (i == 0) view.expand(center);
                if (i == 1) view.contract(center);
                if (i == 2) view.shift(center);
                throw new AssertionError("allowed transform mutation");
            } catch (RegionOperationException expected) {
                errors.add(((com.sk89q.worldedit.util.formatting.text.TranslatableComponent) expected.getRichMessage()).key());
            }
        }
        System.out.println("RF_RESULT factory-mutations " + errors);

        for (var mode : Deform.Mode.values()) {
            var store = new Storage();
            var row = new CuboidRegion(center.add(-2, 0, 0), center.add(2, 0, 0));
            for (int i = -2; i <= 2; i++) store.values.put(center.add(i, 0, 0), state("p" + (i + 2)).toBaseBlock());
            var deform = new Deform("x=-x", mode);
            deform.setOffset(center.toVector3());
            deform.setRegion(new CuboidRegion(center, center));
            var context = new EditContext();
            context.setRegion(row);
            var session = new LocalSession();
            session.setTimeout(-1);
            context.setSession(session);
            try (var edit = api.newEditSessionBuilder().world(store).build()) {
                edit.setReorderMode(EditSession.ReorderMode.NONE);
                context.setDestination(edit);
                var operation = deform.createFromContext(context);
                var status = (com.sk89q.worldedit.util.formatting.text.TranslatableComponent)
                        operation.getStatusMessages().iterator().next();
                deform.setMode(Deform.Mode.RAW_COORD);
                deform.setOffset(Vector3.ZERO);
                context.setRegion(null);
                operation.cancel();
                var next = operation.resume(new RunContext());
                assert next == null;
                edit.flushSession();
                var result = new ArrayList<String>();
                for (int i = -2; i <= 2; i++) result.add(store.getBlock(center.add(i, 0, 0)).getBlockType().id());
                System.out.println("RF_RESULT factory-deform " + mode + " " + status.key() + " " + deform + " " + result);
            }
        }
    }

    @SuppressWarnings("deprecation")
    private static void formulas(WorldEdit api) throws Exception {
        var zero = BlockVector3.at(0, 0, 0);
        var left = zero.add(-1, 0, 0);
        var right = zero.add(1, 0, 0);
        var row = new CuboidRegion(left, right);
        var unit = Vector3.at(1, 1, 1);
        var shift = new ScaleAndTranslateTransform(unit, unit);
        var store = new Storage();
        try (var edit = api.newEditSessionBuilder().world(store).build()) {
            var samples = new Samples();
            int count = edit.makeShape(row, shift, samples, "x<0", false, -1);
            assert count == 2;
            System.out.println("RF_RESULT formula-block " + count + " " + samples.points);
            var rule = Expression.compile("type=1;data=0;1", "x", "y", "z", "type", "data");
            count = edit.makeShape(row, Vector3.ZERO, unit, samples, rule, false, -1);
            edit.flushSession();
            assert "minecraft:stone".equals(store.getBlock(zero).getBlockType().id());
            System.out.println("RF_RESULT formula-legacy " + count + " " + store.getBlock(zero).getBlockType().id());
            var incomplete = Expression.compile("x", "x", "y", "z");
            try {
                edit.makeShape(row, shift, samples, incomplete, false, -1);
                throw new AssertionError("missing type");
            } catch (IllegalStateException expected) {
                System.out.println("RF_RESULT formula-variable " + expected.getMessage());
            }
            int first = samples.points.size();
            int empty = edit.makeShape(row, Vector3.ZERO, unit, samples, "0", true);
            int full = edit.makeShape(row, Vector3.ZERO, unit, samples, "1", true, -1);
            System.out.println("RF_RESULT formula-hollow " + empty + " " + full + " " + (samples.points.size() - first));
        }

        store = new Storage();
        var a = state("left").toBaseBlock();
        var b = state("right").toBaseBlock();
        store.values.put(left, a);
        store.values.put(right, b);
        try (var edit = api.newEditSessionBuilder().world(store).build()) {
            edit.setReorderMode(EditSession.ReorderMode.NONE);
            int count = edit.deformRegion(row, Vector3.ZERO, unit, "x=-x");
            edit.flushSession();
            assert store.getBlock(left).equals(b.toImmutableState()) && store.getBlock(right).equals(a.toImmutableState());
            System.out.println("RF_RESULT formula-alias " + count + " " + store.getBlock(left).getBlockType().id()
                    + " " + store.getBlock(right).getBlockType().id());
            var single = new CuboidRegion(zero, zero);
            var move = Expression.compile("x=0.49;y=-1;z=-1", "x", "y", "z");
            int first = edit.deformRegion(single, shift, move, -1, store, shift);
            edit.flushSession();
            assert store.getBlock(zero).equals(a.toImmutableState());
            int second = edit.deformRegion(single, shift, "x=-2.5;y=-1;z=-1", -1, store, shift);
            edit.flushSession();
            assert store.getBlock(zero).equals(b.toImmutableState());
            System.out.println("RF_RESULT formula-round " + first + " " + second);
        }

        var cold = new BiomeType("test:ice");
        var warm = new BiomeType("test:dunes");
        store = new Storage();
        try (var edit = api.newEditSessionBuilder().world(store).build()) {
            int count = edit.makeBiomeShape(row, shift, cold, "x<0", false, -1);
            int none = edit.makeBiomeShape(row, Vector3.ZERO, unit, cold, "1", true);
            int one = edit.makeBiomeShape(row, Vector3.ZERO, unit, warm, "x>0", true, -1);
            assert count == 2 && none == 0 && one == 1;
            System.out.println("RF_RESULT formula-biomes " + count + " " + none + " " + one);
            var seen = new ArrayList<String>();
            var shape = new ArbitraryBiomeShape(new CuboidRegion(zero, zero)) {
                @Override protected BiomeType getBiome(int x, int y, int z, BiomeType fallback) {
                    seen.add(x + "," + y + "," + z + "=" + fallback.id());
                    return x == 1 ? null : warm;
                }
            };
            edit.setMask(point -> false);
            int first = shape.generate(edit, cold, true);
            int second = shape.generate(edit, warm, true);
            assert first == 1 && second == 1 && seen.size() == 2;
            System.out.println("RF_RESULT formula-cache " + first + " " + second + " " + seen);
        }
    }

    private static void gravity(WorldEdit api) throws Exception {
        var air = foliage("gravity-air", true, false).toBaseBlock();
        var rock = foliage("gravity-rock", false, false).toBaseBlock();
        var tagged = foliage("gravity-tag", false, false)
                .toBaseBlock(LinCompoundTag.builder().putString("key", "retained").build());
        var zero = BlockVector3.ZERO;
        class Pit extends NullWorld {
            final Map<BlockVector3, BaseBlock> values = new HashMap<>();
            final List<String> calls = new ArrayList<>();

            @Override public int getMaxY() { return 4; }
            @Override public int getMinY() { return -2; }
            @Override public BaseBlock getFullBlock(BlockVector3 p) {
                calls.add("r" + p);
                return values.getOrDefault(p, air);
            }
            @Override public BlockState getBlock(BlockVector3 p) {
                return values.getOrDefault(p, air).toImmutableState();
            }
            @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 p, T value,
                    SideEffectSet effects) {
                calls.add("w" + p + "=" + value.getBlockType().id());
                values.put(p, value.toBaseBlock());
                return true;
            }
        }

        var pit = new Pit();
        pit.values.put(zero, tagged);
        pit.values.put(zero.withY(1), rock);
        pit.values.put(zero.withY(2), rock);
        try (var edit = api.newEditSession(pit)) {
            edit.disableBuffering();
            new GravityBrush(2).build(edit, zero, null, 0);
        }
        assert pit.values.get(zero.withY(-2)).equals(tagged);
        assert pit.values.get(zero).equals(rock);
        assert pit.values.get(zero.withY(1)).getBlockType() == BlockTypes.AIR;
        assert pit.values.get(zero.withY(2)).getBlockType() == BlockTypes.AIR;
        System.out.println("RF_RESULT gravity-chain " + pit.calls);
        pit = new Pit();
        try (var edit = api.newEditSession(pit)) {
            new GravityBrush(null).build(edit, zero, null, 1.25);
        }
        assert pit.calls.size() == 27 : pit.calls;
        System.out.println("RF_RESULT gravity-fraction " + pit.calls);
        pit = new Pit();
        try (var edit = api.newEditSession(pit)) {
            new GravityBrush(100).build(edit, zero, null, 0);
            new GravityBrush(-1).build(edit, zero, null, 2);
            new GravityBrush(null).build(edit, zero, null, -1);
            new GravityBrush(null).build(edit, zero, null, Double.NaN);
        }
        assert pit.calls.size() == 7;
        System.out.println("RF_RESULT gravity-clip " + pit.calls);
        pit = new Pit();
        var first = BlockVector3.at(-1, 0, -1);
        pit.values.put(first, tagged);
        try (var edit = api.newEditSession(pit)) {
            edit.disableBuffering();
            new GravityBrush(1).build(edit, zero, null, .5);
        }
        assert pit.values.get(first.withY(-1)).equals(tagged);
        System.out.println("RF_RESULT gravity-order " + pit.calls);
        pit = new Pit();
        pit.values.put(zero, tagged);
        try (var edit = api.newEditSessionBuilder().world(pit).maxBlocks(1).build()) {
            edit.disableBuffering();
            try {
                new GravityBrush(1).build(edit, zero, null, 0);
                throw new AssertionError("missing gravity limit");
            } catch (MaxChangedBlocksException expected) {
                assert expected.getBlockLimit() == 1;
            }
        }
        assert pit.values.get(zero.withY(-1)).equals(tagged) && pit.values.get(zero).equals(tagged);
        System.out.println("RF_RESULT gravity-limit " + pit.calls);
        pit = new Pit();
        pit.values.put(zero, tagged);
        try (var edit = api.newEditSession(pit)) {
            edit.setMask(point -> false);
            new GravityBrush(null).build(edit, zero, null, 1);
            assert edit.size() == 0;
        }
        System.out.println("RF_RESULT gravity-masked " + pit.values.size());
        trace.clear();
    }

    @SuppressWarnings({"deprecation", "removal"})
    private static void quirks() throws Exception {
        var container = new BlockType("test:inventory") {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of(); }
            @Override public BlockMaterial getMaterial() {
                return new PassthroughBlockMaterial(super.getMaterial()) {
                    @Override public boolean hasContainer() { return true; }
                };
            }
        }.getDefaultState();
        var ice = BlockTypes.ICE.getDefaultState();
        var replacement = state("replacement");
        var effects = SideEffectSet.none();
        var biome = new BiomeType("test:replacement");
        var failure = new Failure();
        class Target extends NullWorld {
            BlockState current = container;
            boolean fail;
            @Override public BlockState getBlock(BlockVector3 p) {
                assert p == A;
                trace.add("read:" + current.getBlockType().id());
                return current;
            }
            @Override public boolean clearContainerBlockContents(BlockVector3 p) {
                assert p == A;
                trace.add("clear");
                return false;
            }
            @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 p, T value, SideEffectSet flags)
                    throws WorldEditException {
                assert p == A && value == BlockTypes.AIR.getDefaultState();
                trace.add("air");
                if (fail) throw failure;
                return false;
            }
            @Override public Set<SideEffect> applySideEffects(BlockVector3 p, BlockState previous, SideEffectSet flags) {
                assert p == A && previous == current && flags == effects;
                trace.add("apply");
                return Set.of();
            }
        }
        var world = new Target();
        var delegate = new AbstractDelegateExtent(world) {
            @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 p, T block) {
                assert p == A && block == replacement;
                trace.add("delegate");
                return false;
            }
            @Override public boolean setBiome(BlockVector3 p, BiomeType next) {
                assert p == B && next == biome;
                trace.add("biome");
                return false;
            }
        };
        var blocks = new com.sk89q.worldedit.extent.world.BlockQuirkExtent(delegate, world);
        assert !blocks.setBlock(A, replacement);
        assert trace.equals(List.of("read:test:inventory", "clear", "delegate")) : trace;
        System.out.println("RF_RESULT container " + trace);
        trace.clear();
        world.current = ice;
        assert !blocks.setBlock(A, replacement);
        assert trace.equals(List.of("read:minecraft:ice", "air", "delegate")) : trace;
        System.out.println("RF_RESULT ice " + trace);
        trace.clear();
        world.fail = true;
        try {
            blocks.setBlock(A, replacement);
            throw new AssertionError();
        } catch (Failure caught) {
            assert caught == failure && trace.equals(List.of("read:minecraft:ice", "air"));
            System.out.println("RF_RESULT ice-failure " + trace);
        }
        trace.clear();
        world.current = replacement;
        assert !blocks.setBlock(A, replacement);
        assert !new com.sk89q.worldedit.extent.world.BiomeQuirkExtent(delegate).setBiome(B, biome);
        assert trace.equals(List.of("read:test:replacement", "delegate", "biome")) : trace;
        System.out.println("RF_RESULT plain " + trace);
        trace.clear();
        var apply = new com.sk89q.worldedit.function.block.ApplySideEffect(world, effects);
        assert apply.apply(A);
        world.current = container;
        assert apply.apply(A);
        assert trace.equals(List.of("read:test:replacement", "apply", "read:test:inventory", "apply")) : trace;
        System.out.println("RF_RESULT effects " + trace);
        trace.clear();

        for (WorldEditException error : List.of(new com.sk89q.worldedit.MissingWorldException(),
                new com.sk89q.worldedit.world.WorldUnloadedException())) {
            var key = ((com.sk89q.worldedit.util.formatting.text.TranslatableComponent) error.getRichMessage()).key();
            System.out.println("RF_RESULT world-error " + key + " " + error.getMessage());
        }
        var denied = new com.sk89q.worldedit.DisallowedItemException("test:denied");
        var unknown = new com.sk89q.worldedit.UnknownItemException("test:missing");
        var invalid = new com.sk89q.worldedit.InvalidItemException("test:invalid", "bad value");
        assert denied.getMessage() == null && unknown.getMessage() == null;
        System.out.println("RF_RESULT legacy-item " + denied.getID() + " " + unknown.getID() + " "
                + invalid.getID() + " " + invalid.getMessage());
    }

    public static void main(String[] args) throws Exception {
        // Initialize this native dependency outside EventBus, which wraps and reports failures.
        assert SideEffectSet.defaults().doesApplyAny();
        var config = new LocalConfiguration() {
            @Override public void load() {}
        };
        Watchdog watchdog = () -> trace.add("watchdog");
        var platform = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:edits";
                case "getConfiguration" -> config;
                case "getTranslationManager" -> Messages.get();
                case "getResourceLoader" -> (ResourceLoader) Path.of("registry")::resolve;
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                    Capability.GAME_HOOKS, Preference.NORMAL, Capability.WORLD_EDITING, Preference.NORMAL);
                case "getDataFixer" -> null;
                case "getRegistries" -> BundledRegistries.getInstance();
                case "getWatchdog" -> watchdog;
                case "setGameHooksEnabled" -> null;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        if (args.length == 0 || args[0].equals("formula") || args[0].equals("quirks") || args[0].equals("weather") || args[0].equals("gravity") || args[0].equals("flow") || args[0].equals("garden") || args[0].equals("terrain") || args[0].equals("layers") || args[0].equals("reorder")
                || args[0].equals("generation") || args[0].equals("forest") || args[0].equals("masked-forest")) {
            BlockType.REGISTRY.register("minecraft:air", new BlockType("minecraft:air"));
        }
        if (args.length == 0 || args[0].equals("formula") || args[0].equals("quirks") || args[0].equals("weather") || args[0].equals("garden") || args[0].equals("reorder") || args[0].equals("layers") || args[0].equals("generation")) {
            if (args.length == 0 || args[0].equals("quirks") || args[0].equals("weather")) weatherBlocks();
            var persistent = new BooleanProperty("persistent", List.of(false, true));
            BlockType.REGISTRY.register("minecraft:oak_leaves", new BlockType("minecraft:oak_leaves") {
                @Override public Map<String, ? extends Property<?>> getPropertyMap() {
                    return Map.of("persistent", persistent);
                }
            });
            for (String id : List.of("stone", "sand", "torch", "cactus", "oak_log", "grass_block", "dirt",
                    "pumpkin", "short_grass", "poppy", "dandelion", "dead_bush")) {
                BlockType.REGISTRY.register("minecraft:" + id, new BlockType("minecraft:" + id));
            }
        }
        var api = WorldEdit.getInstance();
        var listener = new Listener();
        api.getPlatformManager().register(platform);
        api.getEventBus().register(listener);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            if (args.length == 0 || args[0].equals("quirks")) {
                trace.clear();
                quirks();
            }
            if (args.length == 0 || args[0].equals("gravity")) {
                trace.clear();
                gravity(api);
            }
            if (args.length == 0 || args[0].equals("located")) {
                trace.clear();
                located(api);
            }
            if (args.length == 0 || args[0].equals("factory")) {
                trace.clear();
                factory(api);
                trace.clear();
            }
            if (args.length == 0 || args[0].equals("ordinary")) {
                edits(api);
                failure();
                trace.clear();
            }
            if (args.length == 0 || args[0].equals("snapshot")) {
                restore(api.newEditSessionBuilder().world(new Storage()), state("snapshot").toBaseBlock());
                trace.clear();
            }
            if (args.length == 0 || args[0].equals("session")) {
                sessions();
                trace.clear();
            }
            if (args.length == 0 || args[0].equals("regions")) {
                filters(api);
                stacking(api);
                movement(api);
                resizing();
                surfaces(api);
                chunks();
            }
            if (args.length == 0 || args[0].equals("weather")) {
                trace.clear();
                weather(api);
            }
            if (args.length == 0 || args[0].equals("morph")) {
                trace.clear();
                morph(api);
            }
            if (args.length == 0 || args[0].equals("flow")) {
                trace.clear();
                flow(api);
            }
            if (args.length == 0 || args[0].equals("hollow")) {
                trace.clear();
                hollow(api);
            }
            if (args.length == 0 || args[0].equals("layers")) {
                trace.clear();
                layers(api);
            }
            if (args.length == 0 || args[0].equals("shells")) {
                trace.clear();
                shells(api);
            }
            if (args.length == 0 || args[0].equals("paths")) {
                trace.clear();
                paths(api);
            }
            if (args.length == 0 || args[0].equals("shapes")) {
                trace.clear();
                shapes(api);
            }
            if (args.length == 0 || args[0].equals("brushes")) {
                trace.clear();
                brushes(api, platform);
            }
            if (args.length == 0 || args[0].equals("terrain")) {
                trace.clear();
                distribution(api);
                trace.clear();
                terrain(api);
            }
            if (args.length == 0 || args[0].equals("batch")) {
                trace.clear();
                batching(api);
            }
            if (args.length == 0 || args[0].equals("reorder")) {
                trace.clear();
                reorder(api);
            }
            if (args.length == 0 || args[0].equals("generation")) {
                trace.clear();
                generation(api);
            }
            if (args.length == 0 || args[0].equals("forest")) {
                trace.clear();
                forest(api);
            }
            if (args.length == 0 || args[0].equals("garden")) {
                trace.clear();
                gardens(api, platform);
            }
            if (args.length == 0 || args[0].equals("formula")) {
                trace.clear();
                formulas(api);
                factories(api);
            }
            if (args.length == 1 && args[0].equals("masked-forest")) replacementBoundary(api);
        } finally {
            api.getEventBus().unregister(listener);
            api.getPlatformManager().unregister(platform);
        }
    }
}
