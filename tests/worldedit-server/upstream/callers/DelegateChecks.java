// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.extent.transform.BlockTransformExtent;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.OperationQueue;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.transform.AffineTransform;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.registry.state.DirectionalProperty;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

public final class DelegateChecks {
    private DelegateChecks() {}
    private static final List<String> TRACE = new ArrayList<>();

    private static final class Failed extends WorldEditException {
        private static final long serialVersionUID = 1L;
    }

    private record Task(String name, Operation next) implements Operation {
        @Override public Operation resume(RunContext ctx) {
            TRACE.add(name + ":" + ctx.shouldContinue());
            return next;
        }
        @Override public void cancel() { TRACE.add("cancel-" + name); }
        @Override @Deprecated public void addStatusMessages(List<String> messages) { messages.add(name); }
    }

    private static final class Local implements Extent {
        final DirectionalProperty facing = new DirectionalProperty("facing",
            List.of(Direction.NORTH, Direction.WEST, Direction.SOUTH, Direction.EAST));
        final BlockType type = new BlockType("worldedit:direction") {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of("facing", facing); }
        };
        final BlockState initial = type.getDefaultState();
        final BiomeType biome = new BiomeType("worldedit:observed");
        final List<Entity> entities = new ArrayList<>();
        final Failed error = new Failed();
        Operation work;
        boolean reject;
        @Override public BlockState getBlock(BlockVector3 p) { TRACE.add("read:" + p.y()); return initial; }
        @Override public BaseBlock getFullBlock(BlockVector3 p) { TRACE.add("full:" + p.z()); return initial.toBaseBlock(); }
        @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 p, T block) throws WorldEditException {
            TRACE.add("set:" + p.x() + ":" + block.getState(facing));
            if (reject) throw error;
            return true;
        }
        @Override public List<Entity> getEntities() { return entities; }
        @Override public List<Entity> getEntities(Region region) { TRACE.add("region"); return entities; }
        @Override public Entity createEntity(Location location, BaseEntity state) { TRACE.add("create"); return null; }
        @Override public BlockVector3 getMinimumPoint() { return BlockVector3.ZERO; }
        @Override public BlockVector3 getMaximumPoint() { return BlockVector3.at(31, 16, 9); }
        @Override public BiomeType getBiome(BlockVector3 p) { TRACE.add("biome:" + p.y()); return biome; }
        @Override public boolean setBiome(BlockVector3 p, BiomeType value) { TRACE.add("biomeset:" + p.y()); return value == biome; }
        @Override public Operation commit() { TRACE.add("commit"); return work; }
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws Exception {
        var source = new Local();
        var rot = new AffineTransform().rotateY(-90);
        var view = new BlockTransformExtent(source, rot);
        var position = BlockVector3.at(1, 2, 3);
        if (view.getExtent() != source || view.getTransform() != rot) throw new AssertionError();
        TRACE.add("bounds:" + view.getMinimumPoint().x() + "/" + view.getMaximumPoint().y());
        var read = view.getBlock(position);
        TRACE.add("state:" + read.getState(source.facing));
        TRACE.add("base:" + view.getFullBlock(position).getState(source.facing));
        if (!view.setBlock(position, read)) throw new AssertionError();
        source.reject = true;
        try {
            view.setBlock(position, source.initial.toBaseBlock());
            throw new AssertionError();
        } catch (Failed failure) {
            if (failure != source.error) throw failure;
        }
        if (view.getEntities() != source.entities || view.getEntities(null) != source.entities ||
            view.createEntity(null, null) != null) throw new AssertionError();
        if (view.getBiome(position) != source.biome || !view.setBiome(position, source.biome)) throw new AssertionError();
        if (view.getBiome(BlockVector2.at(5, 6)) != source.biome || !view.fullySupports3DBiomes()) throw new AssertionError();
        if (view.commit() != null) throw new AssertionError();
        var run = new RunContext();
        var first = new Task("one", new Task("continuation", null));
        var second = new Task("two", null);
        var layer = new AbstractDelegateExtent(source) {
            @Override protected Operation commitBefore() { TRACE.add("before"); return first; }
        };
        if (layer.commit() != first) throw new AssertionError();
        source.work = second;
        if (view.commit() != second) throw new AssertionError();
        Operation next = layer.commit();
        for (var component : next.getStatusMessages()) {
            TRACE.add("status:" + ((com.sk89q.worldedit.util.formatting.text.TextComponent) component).content());
        }
        for (int i = 0; i < 3; i++) {
            if (next == null) throw new AssertionError();
            next = next.resume(run);
        }
        if (next != null) throw new AssertionError();
        var queue = new OperationQueue(first, second);
        queue.offer(new Task("three", null));
        queue.resume(run);
        queue.cancel();
        queue.resume(run);
        System.out.println("RF_RESULT delegate " + TRACE);
    }
}
