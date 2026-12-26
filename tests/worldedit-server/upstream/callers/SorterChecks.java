package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.internal.util.RegionOptimizedVectorSorter;
import com.sk89q.worldedit.math.BlockVector3;
import java.nio.ByteBuffer;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.IdentityHashMap;
import java.util.LinkedList;
import java.util.List;
import java.util.Random;
import java.util.concurrent.ExecutionException;

public final class SorterChecks {
    private SorterChecks() {}

    private static void sample(int size) throws NoSuchAlgorithmException {
        var src = new ArrayList<BlockVector3>(size);
        var index = new IdentityHashMap<BlockVector3, Integer>();
        int[] heights = { 0, 1, -1, 65536, 1 << 20, -2048, Integer.MIN_VALUE, Integer.MAX_VALUE };
        int[] coords = { 0, 1, 16, -1, -16, -17, 511, -512, 512, -513, 30_000_000, -30_000_000 };
        var random = new Random(7919 + size);
        for (int i = 0; i < size; i++) {
            int x = coords[random.nextInt(coords.length)];
            int y = heights[random.nextInt(heights.length)];
            int z = coords[random.nextInt(coords.length)];
            var point = new BlockVector3(x, y, z);
            index.put(point, i);
            src.add(point);
        }
        var sequential = new ArrayList<>(src);
        RegionOptimizedVectorSorter.sort(false, sequential);
        var parallel = new LinkedList<>(src);
        RegionOptimizedVectorSorter.sort(true, parallel);
        RegionOptimizedVectorSorter.sort(src);
        var indices = ByteBuffer.allocate(size * Integer.BYTES);
        var it = parallel.iterator();
        for (int i = 0; i < size; i++) {
            var point = src.get(i);
            assert point == sequential.get(i);
            assert point == it.next();
            indices.putInt(index.remove(point));
        }
        assert index.isEmpty();
        var digest = MessageDigest.getInstance("SHA-256").digest(indices.array());
        System.out.println("RF_RESULT order " + size + " " + HexFormat.of().formatHex(digest));
    }

    private static void interrupted(boolean parallel, boolean broken) {
        var a = new BlockVector3(0, 0, 0);
        var b = broken ? null : new BlockVector3(0, 1, 0);
        var points = Arrays.asList(a, b);
        boolean sorted = false;
        Thread.currentThread().interrupt();
        try {
            RegionOptimizedVectorSorter.sort(parallel, points);
            // A stock worker can finish before Future.get checks interruption.
            assert !broken;
            sorted = true;
        } catch (IllegalStateException ex) {
            assert parallel && ex.getCause() instanceof InterruptedException;
        } catch (NullPointerException ex) {
            assert !parallel && broken;
        } catch (RuntimeException ex) {
            assert parallel && broken && ex.getCause() instanceof ExecutionException
                && ex.getCause().getCause() instanceof NullPointerException;
        } finally {
            boolean retained = Thread.interrupted();
            assert retained;
        }
        assert points.get(0) == (sorted ? b : a);
        assert points.get(1) == (sorted ? a : b);
        System.out.println("RF_RESULT retained interrupt " + parallel + " " + broken);
    }

    public static void main(String[] args) throws NoSuchAlgorithmException {
        interrupted(true, false);
        interrupted(false, false);
        interrupted(true, true);
        interrupted(false, true);
        for (int n : new int[]{0, 1, 2, 17, 101, 65_535, 65_536, 65_537, 200_001}) sample(n);
        var a = new BlockVector3(1, -1, 3);
        var b = new BlockVector3(1, -1, 3);
        var c = new BlockVector3(1, -1, 19);
        var tied = new ArrayList<>(List.of(b, c, b, a));
        RegionOptimizedVectorSorter.sort(tied);
        assert tied.get(0) == b && tied.get(1) == c && tied.get(2) == b && tied.get(3) == a;
        RegionOptimizedVectorSorter.sort(List.of());
        RegionOptimizedVectorSorter.sort(List.of(a));
        try {
            RegionOptimizedVectorSorter.sort(List.of(a, b));
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("RF_RESULT immutable");
        }
        for (boolean parallel : new boolean[]{false, true}) {
            RegionOptimizedVectorSorter.sort(parallel, Arrays.asList((BlockVector3) null));
            var broken = new ArrayList<>(Arrays.asList(a, null, b));
            try {
                RegionOptimizedVectorSorter.sort(parallel, broken);
                throw new AssertionError();
            } catch (RuntimeException expected) {
                var names = new ArrayList<String>();
                for (Throwable t = expected; t != null; t = t.getCause()) names.add(t.getClass().getSimpleName());
                assert broken.get(0) == a && broken.get(1) == null && broken.get(2) == b;
                System.out.println("RF_RESULT null " + parallel + " " + names);
            }
        }
    }
}
