// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.blocks.BaseItem;
import com.sk89q.worldedit.extent.NullExtent;
import com.sk89q.worldedit.function.Contextual;
import com.sk89q.worldedit.function.EditContext;
import com.sk89q.worldedit.function.FlatRegionMaskingFilter;
import com.sk89q.worldedit.function.ItemUseFunction;
import com.sk89q.worldedit.function.LayerFunction;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.factory.Apply;
import com.sk89q.worldedit.function.factory.ApplyLayer;
import com.sk89q.worldedit.function.factory.ApplyRegion;
import com.sk89q.worldedit.function.factory.BiomeFactory;
import com.sk89q.worldedit.function.factory.Paint;
import com.sk89q.worldedit.function.mask.NoiseFilter2D;
import com.sk89q.worldedit.function.operation.Operations;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.function.util.ChangeLimitingFilter;
import com.sk89q.worldedit.function.util.FlatRegionOffset;
import com.sk89q.worldedit.function.visitor.FlatRegionVisitor;
import com.sk89q.worldedit.function.visitor.LayerVisitor;
import com.sk89q.worldedit.function.visitor.RegionVisitor;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.item.ItemType;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** Exercise the lazy factories from a caller compiled against the original WorldEdit distribution. */
public final class FactoryChecks {
    private static final BlockVector3 POINT = BlockVector3.at(-2, 3, 4);
    private static final CuboidRegion ONE = new CuboidRegion(POINT, POINT);
    private static final CuboidRegion BOX = new CuboidRegion(POINT, POINT.add(2, 1, 0));

    private FactoryChecks() {}

    private static void record(String name, Object... values) {
        System.out.println("RF_RESULT " + name + " " + Arrays.toString(values));
    }

    private static String rejected(Runnable run) {
        try {
            run.run();
            throw new AssertionError("expected rejection");
        } catch (IllegalArgumentException | NullPointerException ex) {
            return ex.getClass().getSimpleName() + " " + ex.getMessage();
        }
    }

    @SuppressWarnings("deprecation")
    private static void regions() throws WorldEditException {
        var context = new EditContext();
        var trace = new ArrayList<BlockVector3>();
        Contextual<RegionFunction> capture = given -> {
            assert given == context;
            given.setRegion(ONE);
            return point -> trace.add(point) && point.y() == 3;
        };
        record("empty", context.getDestination(), context.getRegion(), context.getFill(), context.getSession());
        Pattern fill = new Pattern() {};
        context.setFill(fill);
        var target = new NullExtent();
        context.setDestination(target);
        record("required", rejected(() -> context.setDestination(null)), context.getDestination() == target,
            context.getFill() == fill, rejected(() -> new Apply(null, capture)));
        context.setFill(null);
        context.setSession(null);
        context.setRegion(BOX);
        var first = (RegionVisitor) new Apply(ONE, capture).createFromContext(context);
        assert trace.isEmpty() && context.getRegion() == ONE;
        Operations.complete(first);
        record("before-callback", trace, first.getAffected());
        trace.clear();
        var next = (RegionVisitor) new ApplyRegion(BOX, capture).createFromContext(context);
        context.setRegion(null);
        Operations.complete(next);
        record("before-resume", trace, next.getAffected(), context.getFill());
        trace.clear();
        Operations.complete(new ApplyRegion(BOX, capture).createFromContext(context));
        record("fallback", trace);
        trace.clear();
        context.setRegion(null);
        Operations.complete(new Apply(capture).createFromContext(context));
        Operations.complete(new ApplyRegion(capture).createFromContext(context));
        record("implicit", trace);
    }

    private static void layers() throws WorldEditException {
        var context = new EditContext();
        var trace = new ArrayList<String>();
        Contextual<LayerFunction> layer = given -> new LayerFunction() {
            @Override public boolean isGround(BlockVector3 point) {
                trace.add("test " + point);
                return point.y() == 4;
            }
            @Override public boolean apply(BlockVector3 point, int depth) {
                trace.add("apply " + point + "/" + depth);
                return true;
            }
        };
        context.setRegion(BOX);
        Operations.complete(new ApplyLayer(ONE, layer).createFromContext(context));
        record("depth", trace);
        trace.clear();
        context.setRegion(null);
        Operations.complete(new ApplyLayer(ONE, layer).createFromContext(context));
        record("above", trace);

        Contextual<RegionFunction> edit = given -> point -> { throw new AssertionError(point); };
        record("density", rejected(() -> new Paint(edit, -0.5)), rejected(() -> new Paint(edit, 1.5)),
            rejected(() -> new Paint(edit, Double.NaN)));
        var paint = new Paint(new NullExtent(), BOX, edit, 1);
        var destination = new NullExtent() {
            @Override public BlockState getBlock(BlockVector3 point) {
                throw new IllegalArgumentException("target " + point);
            }
        };
        context.setDestination(destination);
        context.setRegion(ONE);
        var operation = (LayerVisitor) paint.createFromContext(context);
        var repeated = (LayerVisitor) paint.createFromContext(context);
        record("paint", ((NoiseFilter2D) operation.getMask()).getDensity(), operation.getMask() != repeated.getMask());
        context.setDestination(new NullExtent());
        try {
            Operations.complete(operation);
            throw new AssertionError("Expected bound extent");
        } catch (IllegalArgumentException expected) {
            record("bound", expected.getMessage());
        }
    }

    private static void columns() throws WorldEditException {
        var calls = new ArrayList<BlockVector2>();
        var offset = new FlatRegionOffset(BlockVector2.UNIT_X, calls::add);
        var mask = new FlatRegionMaskingFilter(column -> column.x() != -1, offset);
        var flat = new FlatRegionVisitor(BOX, mask);
        flat.cancel();
        Operations.complete(flat);
        record("masked", calls, flat.getAffected());
        offset.setOffset(BlockVector2.at(-8, 4));
        Operations.complete(flat);
        record("repeat", calls, flat.getAffected(), offset.getOffset());
        var status = (TranslatableComponent) flat.getStatusMessages().iterator().next();
        record("status", status.key(), status.color(), status.args().getFirst());
        var partial = new FlatRegionVisitor(BOX, column -> {
            if (column.x() == -1) throw new MaxChangedBlocksException(1);
            return true;
        });
        try {
            Operations.complete(partial);
            throw new AssertionError("expected partial operation");
        } catch (MaxChangedBlocksException ex) {
            record("partial", partial.getAffected(), ex.getBlockLimit());
        }
    }

    private static void delegates() throws WorldEditException {
        var context = new EditContext();
        var trace = new ArrayList<String>();
        var item = new BaseItem(new ItemType("minecraft:stick"));
        var world = new NullWorld() {
            @Override public boolean setBiome(BlockVector3 point, BiomeType biome) {
                trace.add(point + "=" + biome.id());
                return point == POINT;
            }
            @Override public boolean useItem(BlockVector3 point, BaseItem actual, Direction face) {
                assert actual == item;
                trace.add(point + "=" + face.name());
                return face == Direction.UP;
            }
        };
        context.setDestination(world);
        var factory = new BiomeFactory(new BiomeType("example:cool"));
        var biome = factory.createFromContext(context);
        context.setDestination(new NullExtent());
        record("biome", factory, biome.apply(POINT), trace);
        record("item", new ItemUseFunction(world, item).apply(POINT),
            new ItemUseFunction(world, item, Direction.NORTH).apply(POINT), trace);

        var count = new ChangeLimitingFilter(2, point -> {
            if (point.x() == 0) throw new MaxChangedBlocksException(9);
            return false;
        });
        record("zero", count.apply(POINT));
        try {
            count.apply(BlockVector3.ZERO);
            throw new AssertionError("delegate must throw");
        } catch (MaxChangedBlocksException ex) {
            record("delegate", ex.getBlockLimit());
        }
        try {
            count.apply(POINT);
            throw new AssertionError("limit must be exhausted");
        } catch (MaxChangedBlocksException ex) {
            record("limit", ex.getBlockLimit(), rejected(() -> new ChangeLimitingFilter(-1, p -> true)));
        }
    }

    public static void main(String[] args) throws WorldEditException {
        regions();
        layers();
        columns();
        delegates();
    }
}
