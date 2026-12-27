// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.event.extent.EditSessionEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.extension.platform.Watchdog;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.buffer.internal.BatchingExtent;
import com.sk89q.worldedit.extent.validation.BlockChangeLimiter;
import com.sk89q.worldedit.extent.world.SideEffectExtent;
import com.sk89q.worldedit.function.operation.Operations;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.session.request.Request;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.eventbus.EventHandler;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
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

    public static void main(String[] args) throws Exception {
        var config = new LocalConfiguration() {
            @Override public void load() {}
        };
        Watchdog watchdog = () -> trace.add("watchdog");
        var platform = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:edits";
                case "getConfiguration" -> config;
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                    Capability.GAME_HOOKS, Preference.NORMAL);
                case "getRegistries" -> BundledRegistries.getInstance();
                case "getWatchdog" -> watchdog;
                case "setGameHooksEnabled" -> null;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        var api = WorldEdit.getInstance();
        var listener = new Listener();
        api.getPlatformManager().register(platform);
        api.getEventBus().register(listener);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            edits(api);
            failure();
        } finally {
            api.getEventBus().unregister(listener);
            api.getPlatformManager().unregister(platform);
        }
    }
}
