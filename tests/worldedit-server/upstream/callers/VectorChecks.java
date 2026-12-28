package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.math.BitMath;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.MathUtils;
import com.sk89q.worldedit.math.RegionOptimizedChunkComparator;
import com.sk89q.worldedit.math.RegionOptimizedComparator;
import com.sk89q.worldedit.math.Vector2;
import com.sk89q.worldedit.math.Vector3;
import java.util.Arrays;
import java.util.Random;

public final class VectorChecks {
    private VectorChecks() {}

    private static void emit(Object... values) {
        System.out.println("RF_RESULT " + Arrays.toString(values));
    }

    private static void packing() {
        int[] edges = {-30_000_000, -1, 0, 1, 30_000_000};
        int count = 0;
        for (int x : edges) {
            for (int z : edges) {
                for (int y : new int[]{-2048, -1, 0, 1, 2047}) {
                    var v = BlockVector3.at(x, y, z);
                    assert BlockVector3.isLongPackable(v);
                    BlockVector3.checkLongPackable(v);
                    long word = v.toLongPackedForm();
                    assert BitMath.unpackX(word) == x && BitMath.unpackY(word) == y && BitMath.unpackZ(word) == z;
                    assert BlockVector3.fromLongPackedForm(word).equals(v);
                    count++;
                }
            }
        }
        emit(count, BlockVector3.UNIT_X.toLongPackedForm(), BlockVector3.UNIT_Y.toLongPackedForm(),
            BlockVector3.UNIT_Z.toLongPackedForm(), BlockVector3.at(-30_000_000, -2048, 30_000_000).toLongPackedForm());
        for (var v : new BlockVector3[]{BlockVector3.at(Integer.MIN_VALUE, 0, 0),
                BlockVector3.at(30_000_001, 0, 0), BlockVector3.at(0, -2049, 0),
                BlockVector3.at(0, 2048, 0), BlockVector3.at(0, 0, -30_000_001),
                BlockVector3.at(0, 0, Integer.MAX_VALUE)}) {
            assert !BlockVector3.isLongPackable(v);
            try {
                v.toLongPackedForm();
                throw new AssertionError(v);
            } catch (IllegalArgumentException error) {
                assert error.getMessage().equals("Location exceeds long packing limits: " + v);
            }
        }
        var random = new Random(18357);
        for (int i = 0; i < 8192; i++) {
            long word = random.nextLong();
            var v = BlockVector3.fromLongPackedForm(word);
            assert v.x() == (int) (word << 38 >> 38);
            assert v.y() == (int) (word >> 52);
            assert v.z() == (int) (word << 12 >> 38);
            if (BlockVector3.isLongPackable(v)) assert v.toLongPackedForm() == word;
        }
        emit(BitMath.mask(32), BitMath.mask(-1), BitMath.fixSign(255, 8),
            BitMath.extractSigned(-1L, 0, 32), BlockVector3.fromLongPackedForm(1L << 25));
    }

    private static void integers() {
        assert BlockVector3.at(0, 0, 0) == BlockVector3.ZERO;
        assert BlockVector3.at(1, 1, 1) == BlockVector3.ONE;
        assert BlockVector3.at(1, 0, 0) != BlockVector3.UNIT_X;
        assert BlockVector2.at(1, 1) == BlockVector2.ONE;
        var a = BlockVector3.at(Integer.MIN_VALUE, -6, 3);
        var b = BlockVector3.at(-1, 7, 1);
        emit(a.add(b, b), a.multiply(b, b), b.cross(a), a.divide(-1), a.abs(), a.shr(-1), b.shl(32, 31, 1));
        assert BlockVector3.at(1, Integer.MIN_VALUE, 0).toPitch() < 0;
        try {
            b.divide(1, 0, 1);
            throw new AssertionError();
        } catch (ArithmeticException e) {
            assert e.getMessage().equals("/ by zero");
        }
        emit(b.dot(a), b.lengthSq(), b.distanceSq(a), b.normalize(), b.clampY(1, 2),
            b.toPitch(), b.toYaw(), a.toParserString(), b.transform2D(30, 1, 2, 4, -0.5));
        try {
            a.clampY(4, 2);
            throw new AssertionError();
        } catch (IllegalArgumentException e) {
            assert e.getMessage().equals("minimum cannot be greater than maximum");
        }
        assert a.clampY(-6, -6) == a;
        assert BlockVector3.sortByCoordsYzx().compare(a, b) < 0;
        var c = a.toBlockVector2();
        var d = BlockVector2.at(-1.5, 2.8);
        assert BlockVector2.COMPARING_GRID_ARRANGEMENT.compare(c, d) > 0;
        emit(c.add(d), c.subtract(c, d), d.multiply(c), c.divide(-1), c.shr(1, 2), d.normalize(),
            c.toVector2(), d.toBlockVector3(-4), d.toVector3(0.25), d.toParserString());
    }

    private static void floating() {
        var a = Vector3.at(-0.0, -1.5, 2.625);
        var b = Vector3.at(1, 2, 3);
        assert Vector3.at(-0.0, 0, -0.0) == Vector3.ZERO;
        assert Vector2.at(1, 1) == Vector2.ONE;
        var order = Vector3.sortByCoordsYzx();
        assert order == Vector3.sortByCoordsYzx();
        assert !(order instanceof java.io.Serializable);
        assert order.compare(a, b) < 0 && order.compare(a, a.withX(0)) < 0;
        assert order.compare(a, a.withZ(Double.NaN)) < 0;
        assert !a.equals(a.withX(0));
        emit(a.floor(), a.ceil(), a.round(), a.abs(), a.toPitch(), a.toYaw(), b.toParserString(),
            a.toBlockPoint(), a.toVector2(), a.clampY(-1, 1));
        emit(a.normalize(), a.cross(b), b.dot(a), b.transform2D(90, 2, 3, 1, -1),
            a.getMinimum(b), b.getMaximum(a), Vector3.ZERO.normalize());
        var c = a.toVector2();
        var d = b.toVector2();
        emit(c.multiply(d, d), c.divide(0), c.distance(d), c.normalize(), d.toParserString(),
            c.toBlockPoint(), c.toVector3(-0.5), d.transform2D(-90, 0, 1, 2, 3));
        var bad = Vector3.at(Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, Double.NaN);
        emit(bad.toBlockPoint(), bad.clampY(-1, 1), bad.toVector2().round(), bad.toParserString());
    }

    private static void scalarMath() {
        assert MathUtils.class.getName().endsWith(".MathUtils");
        emit(MathUtils.SAFE_MIN, MathUtils.divisorMod(-14, 5), MathUtils.divisorMod(14, -5),
            MathUtils.divisorMod(Integer.MIN_VALUE, -1), MathUtils.divisorMod(1, 0));
        double[] turns = {-720, -270, 90, 45.01, -0.0, 3_600_000_000.0, Double.POSITIVE_INFINITY};
        emit(Arrays.stream(turns).mapToObj(MathUtils::dSin).toList(),
            Arrays.stream(turns).mapToObj(MathUtils::dCos).toList());
        emit(Arrays.stream(new double[]{-.1, -.5, .5, Math.nextDown(.5), Double.POSITIVE_INFINITY,
            Double.NEGATIVE_INFINITY, Double.NaN}).mapToObj(MathUtils::roundHalfUp).toList());

        var points = new BlockVector3[]{
            BlockVector3.at(1, 7, 15), BlockVector3.at(499, 0, -1), BlockVector3.at(-1, 4, 512),
            BlockVector3.at(-513, 1, -1), BlockVector3.at(0, -4, 0), BlockVector3.at(-1, 9, -1),
            BlockVector3.at(0, 7, 1), BlockVector3.at(512, 3, -513), BlockVector3.at(0, 7, 0)
        };
        Arrays.sort(points, RegionOptimizedChunkComparator.INSTANCE);
        emit("chunks", Arrays.asList(points));
        Arrays.sort(points, RegionOptimizedComparator.INSTANCE);
        emit("blocks", Arrays.asList(points));
    }

    public static void main(String[] args) {
        packing();
        integers();
        floating();
        scalarMath();
    }
}
