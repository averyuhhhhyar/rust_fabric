// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.function.mask.BiomeMask2D;
import com.sk89q.worldedit.function.mask.BlockStateMask;
import com.sk89q.worldedit.function.mask.BoundedHeightMask;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.Mask2D;
import com.sk89q.worldedit.function.mask.MaskIntersection;
import com.sk89q.worldedit.function.mask.MaskIntersection2D;
import com.sk89q.worldedit.function.mask.MaskUnion;
import com.sk89q.worldedit.function.mask.MaskUnion2D;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.function.mask.OffsetMask;
import com.sk89q.worldedit.function.mask.OffsetMask2D;
import com.sk89q.worldedit.function.mask.SplatterMask;
import com.sk89q.worldedit.function.mask.SplatterMask2D;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.session.request.Request;
import com.sk89q.worldedit.session.request.RequestExtent;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** Also exercise the mutable 2D and single-offset compatibility interfaces. */
@SuppressWarnings("deprecation")
public final class MaskChecks {
    private static final BlockVector3 ZERO = BlockVector3.ZERO;
    private static final BlockVector2 COLUMN = BlockVector2.ZERO;

    private static void report(String name, Object... values) {
        System.out.println("RF_RESULT " + name + " " + List.of(values));
    }

    private static String reject(Runnable action) {
        try {
            action.run();
            throw new AssertionError("Expected a rejection");
        } catch (RuntimeException expected) {
            return expected.getClass().getSimpleName();
        }
    }

    private static void splatter() {
        // Only sample deterministic boundaries. The squared distance of 46341 overflows an int.
        var far = BlockVector3.at(46341, 0, 0);
        var mask = new SplatterMask(ZERO, 0.5, 1);
        report("threshold", mask.test(BlockVector3.UNIT_X), mask.test(far));
        var projected = mask.toMask2D();
        report("columns", projected.getClass().getSimpleName(), projected.test(BlockVector2.UNIT_X),
            projected.test(far.toBlockVector2()));
        report("zero", new SplatterMask(ZERO, 0, 0).test(ZERO),
            new SplatterMask2D(COLUMN, 1, 0).test(COLUMN));
        report("decay", reject(() -> new SplatterMask(ZERO, Double.NaN, 1)),
            reject(() -> new SplatterMask2D(COLUMN, -0.1, 1)), reject(() -> new SplatterMask(ZERO, 1.1, 0)));
    }

    private static void predicates() {
        var band = new BoundedHeightMask(-1, 1);
        report("bounds", band.test(BlockVector3.UNIT_Y), band.test(BlockVector3.UNIT_MINUS_Y),
            band.test(BlockVector3.at(0, 2, 0)), band.toMask2D() == null);
        report("flat", new BoundedHeightMask(0, 0).test(ZERO), reject(() -> new BoundedHeightMask(3, 2)));

        Mask2D positive = point -> point.x() > 0;
        Mask column = Masks.asMask(positive);
        var shift = new OffsetMask(column, BlockVector3.at(1, 4, 0));
        var frozen = shift.toMask2D();
        report("offset", shift.test(ZERO), shift.getMask() == column, frozen.test(COLUMN));
        shift.setOffset(BlockVector3.UNIT_MINUS_X);
        report("snapshot", frozen.test(COLUMN), shift.toMask2D().test(COLUMN), shift.getOffset().x());
        shift.setMask(band);
        report("mutate", shift.test(ZERO), shift.toMask2D() == null, reject(() -> shift.setOffset(null)),
            reject(() -> shift.setMask(null)), shift.getMask() == band);
        var flat = new OffsetMask2D(positive, BlockVector2.UNIT_X);
        assert flat.test(COLUMN);
        flat.setMask(Masks.negate(positive));
        flat.setOffset(COLUMN);
        report("flat-offset", flat.test(COLUMN), flat.getOffset().x(), flat.getMask() == positive,
            reject(() -> flat.setMask(null)), reject(() -> new OffsetMask2D(positive, null)));

        var union = new MaskUnion();
        var flatUnion = new MaskUnion2D(List.of());
        report("empty", union.test(ZERO), union.toMask2D().test(COLUMN), flatUnion.test(COLUMN));
        union.add(column, column);
        union.add(List.of(Masks.asMask(Masks.negate(positive))));
        var projected = union.toMask2D();
        report("union", union.getMasks().size(), projected.getClass().getSimpleName(), projected.test(COLUMN),
            projected.test(BlockVector2.UNIT_X), union.test(ZERO));
        union.add(band);
        union.getMasks().remove(column);
        report("mutable", union.getMasks().size(), union.toMask2D() == null, projected.test(BlockVector2.UNIT_X));
        flatUnion.add(positive, positive);
        flatUnion.add(List.of(Masks.negate(positive)));
        report("intersection", new MaskIntersection2D(flatUnion.getMasks()).test(COLUMN), flatUnion.test(COLUMN),
            new MaskIntersection(column, band).toMask2D() == null);
    }

    private static void requests() {
        var calls = new ArrayList<String>();
        var biome = new BiomeType("test:forest");
        var world = (World) Proxy.newProxyInstance(World.class.getClassLoader(), new Class<?>[]{World.class},
            (self, method, args) -> {
                calls.add(method.getName());
                return switch (method.getName()) {
                    case "getMinimumPoint" -> ZERO;
                    case "getMaximumPoint" -> BlockVector3.ONE;
                    case "getBiome" -> {
                        calls.add(args[0].getClass().getSimpleName());
                        yield biome;
                    }
                    case "getEntities" -> List.of();
                    case "getBlock", "getFullBlock", "createEntity", "commit" -> null;
                    case "setBlock", "setBiome" -> true;
                    default -> throw new AssertionError(method);
                };
            });
        var biomes = new BiomeMask2D(world, List.of());
        assert !biomes.test(COLUMN);
        biomes.add(biome, biome);
        report("biomes", biomes.test(COLUMN), biomes.getBiomes().size(), List.copyOf(calls));
        biomes.getBiomes().clear();
        var request = new RequestExtent();
        var state = new BlockStateMask(request, Map.of("axis", "y"), true);
        report("unbound", biomes.test(COLUMN), state.toMask2D() == null, reject(request::commit));
        calls.clear();
        Request.runWithRequest(() -> {
            Request.request().setWorld(world);
            report("read", request.getMinimumPoint().equals(ZERO), request.getMaximumPoint().equals(BlockVector3.ONE),
                request.getEntities().isEmpty(), request.getEntities(null).isEmpty(),
                request.getBlock(ZERO) == null, request.getFullBlock(ZERO) == null);
            try {
                report("write", request.setBlock(ZERO, null), request.setBiome(ZERO, biome),
                    request.createEntity(null, null) == null, request.commit() == null);
            } catch (Exception failure) {
                throw new AssertionError(failure);
            }
            Request.runWithRequest(() -> report("nested", reject(request::getMinimumPoint)));
            report("restored", request.getBiome(ZERO) == biome, calls);
        });
        assert reject(request::commit).equals("NoSuchElementException");
    }

    public static void main(String[] args) {
        splatter();
        predicates();
        requests();
    }
}
