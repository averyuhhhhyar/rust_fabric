package dev.rustfabric.worldedit.replay;

import com.google.gson.JsonParseException;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.util.Enums;
import com.sk89q.worldedit.util.GuavaUtil;
import com.sk89q.worldedit.util.WeightedChoice;
import com.sk89q.worldedit.util.collection.DoubleArrayList;
import com.sk89q.worldedit.util.collection.MoreStreams;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.function.IOFunction;
import com.sk89q.worldedit.util.function.IORunnable;
import com.sk89q.worldedit.util.function.LevenshteinDistance;
import com.sk89q.worldedit.util.gson.GsonUtil;
import com.sk89q.worldedit.world.biome.BiomeData;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.biome.Biomes;
import com.sk89q.worldedit.world.registry.BiomeRegistry;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;
import java.util.stream.Stream;

/** Stock-compiled registry callbacks and vector decoding without an attached world. */
@SuppressWarnings({"deprecation", "removal"})
public final class AdapterChecks {
    private AdapterChecks() {}

    private static void distance() {
        var metric = new LevenshteinDistance("Blue_Ice", false, LevenshteinDistance.STANDARD_CHARS);
        assert metric.apply("blUe iCe") == 0 && metric.apply(null) == null;
        System.out.println("RF_RESULT separators " + metric.apply("Blue-ices"));
        var ordering = new LevenshteinDistance("Xa", false, Pattern.compile("X"));
        System.out.println("RF_RESULT filtering " + ordering.apply("Xa") + " " + ordering.apply("xa"));
        System.out.println("RF_RESULT units " + LevenshteinDistance.distance("😺X", "\ud83dX")
                + " " + new LevenshteinDistance("a", true).apply("A"));
        try {
            LevenshteinDistance.distance(null, "a");
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("RF_RESULT null " + expected.getMessage());
        }
    }

    private static void choices() {
        var scores = new WeightedChoice<Integer>(n -> n, 4.5);
        assert scores.getChoice().isEmpty();
        scores.consider(3);
        var first = scores.getChoice().orElseThrow();
        scores.consider(5);
        scores.consider(4);
        var best = scores.getChoice().orElseThrow();
        System.out.println("RF_RESULT choice " + first.getValue() + " " + first.getScore()
                + " " + best.getValue() + " " + best.getScore());
        var special = new WeightedChoice<Double>(n -> n, 0);
        special.consider(Double.NaN);
        special.consider(0.0);
        System.out.println("RF_RESULT nan " + special.getChoice().orElseThrow().getValue());
    }

    private static void names() {
        var cold = new BiomeType("test:cold");
        var last = new BiomeType("test:last");
        var missing = new BiomeType("test:missing");
        var seen = new ArrayList<String>();
        var registry = new BiomeRegistry() {
            @Override public Component getRichName(BiomeType type) { throw new AssertionError(); }
            @Override public BiomeData getData(BiomeType type) {
                seen.add(type.id());
                if (type == missing) return null;
                return () -> type == cold ? "Cold Ocean" : "cold-ocean";
            }
        };
        var biomes = List.of(cold, last);
        assert Biomes.findBiomeByName(List.of(), "cold", registry) == null;
        assert Biomes.findBiomeByName(biomes, "COLD_ocean", registry) == last;
        System.out.println("RF_RESULT lookup " + seen);
        seen.clear();
        assert Biomes.findBiomeByName(biomes, "bold_ocean", registry) == last;
        assert Biomes.findBiomeByName(biomes, "oldoceans", registry) == null;
        System.out.println("RF_RESULT cutoff " + seen);
        seen.clear();
        try {
            Biomes.findBiomeByName(List.of(last, missing), "cold ocean", registry);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("RF_RESULT missing " + seen);
        }
    }

    private static void vectors() {
        var gson = GsonUtil.createBuilder().create();
        var v = gson.fromJson("[-1.75, 3.5, \"1e2\"]", Vector3.class);
        var b = gson.fromJson("[-1.75, 3.5, \"5\"]", BlockVector3.class);
        System.out.println("RF_RESULT precise " + v.x() + " " + v.y() + " " + v.z());
        System.out.println("RF_RESULT truncated " + b.x() + " " + b.y() + " " + b.z());
        assert gson.fromJson("null", Vector3.class) == null;
        for (Class<?> type : List.of(Vector3.class, BlockVector3.class)) {
            try {
                gson.fromJson("[1, 2]", type);
                throw new AssertionError();
            } catch (JsonParseException expected) {
                System.out.println("RF_RESULT arity " + expected.getMessage());
            }
        }
        System.out.println("RF_RESULT escape " + GsonUtil.stringValue("<&\n\"😺") + " " + GsonUtil.stringValue(null));
    }

    private static void callbacks() {
        var selected = Enums.findByValue(java.time.DayOfWeek.class, "unknown", "monday", "TUESDAY", "MONDAY");
        assert Enums.findByValue(java.time.DayOfWeek.class) == null;
        assert GuavaUtil.firstNonNull(selected, null) == selected;
        System.out.println("RF_RESULT alias " + GuavaUtil.firstNonNull(null, selected));
        try {
            GuavaUtil.firstNonNull(null, null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            assert Enums.findByValue(java.time.DayOfWeek.class, "bad") == null;
        }
        var visits = new ArrayList<String>();
        var failure = new java.io.IOException("fixture");
        java.util.function.Function<String, String> read = IOFunction.unchecked(value -> {
            visits.add(value);
            if (value == null) throw failure;
            return value;
        });
        Runnable run = IORunnable.unchecked(() -> { throw failure; });
        assert visits.isEmpty() && read.apply("text").equals("text");
        for (Runnable action : List.<Runnable>of(() -> read.apply(null), run)) {
            try {
                action.run();
                throw new AssertionError();
            } catch (java.io.UncheckedIOException expected) {
                assert expected.getCause() == failure;
                visits.add("io");
            }
        }
        var runtime = new IllegalStateException("fixture");
        try {
            IORunnable.unchecked(() -> { throw runtime; }).run();
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            assert expected == runtime;
        }
        System.out.println("RF_RESULT exceptions " + visits);
    }

    private static void pairs() {
        var pairs = new DoubleArrayList<String, Integer>(true);
        pairs.put("same", 1);
        pairs.put(null, null);
        pairs.put("same", 3);
        var reverse = pairs.iterator();
        var last = reverse.next();
        var empty = reverse.next();
        assert empty.getKey() == null && empty.getValue() == null;
        var first = pairs.iterator(false).next();
        assert reverse.next().getValue().equals(first.getValue()) && !reverse.hasNext();
        System.out.println("RF_RESULT pairs " + pairs.size() + " " + last.getValue() + " " + first.getValue());
        try {
            reverse.next();
            throw new AssertionError();
        } catch (java.util.NoSuchElementException expected) {
            assert !reverse.hasNext();
        }
        var rejected = new ArrayList<String>();
        for (Runnable action : List.<Runnable>of(reverse::remove, () -> first.setValue(2))) {
            try {
                action.run();
                throw new AssertionError();
            } catch (UnsupportedOperationException expected) {
                rejected.add("immutable");
            }
        }
        pairs.clear();
        assert first.getKey().equals("same") && last.getValue() == 3;
        System.out.println("RF_RESULT snapshots " + pairs.size() + " " + rejected);
    }

    private static String prefixSize() {
        var visited = new ArrayList<Integer>();
        long count;
        try (var head = MoreStreams.takeUntil(Stream.of(1, 2, 3), value -> {
            visited.add(value);
            return value == 2;
        })) {
            count = head.count();
        }
        assert count == 3 && visited.isEmpty();
        try (var full = MoreStreams.takeWhile(Stream.of(1, 2, 3), value -> true)) {
            assert full.toList().equals(List.of(1, 2, 3));
        }
        try (var head = MoreStreams.takeWhile(Stream.of(1, 2, 3), value -> value < 2)) {
            head.toList();
            throw new AssertionError("Short prefix accepted as a fixed-size stream");
        } catch (IllegalStateException expected) {
            return count + " " + visited + " " + expected.getMessage();
        }
    }

    private static void streams() {
        var visits = new ArrayList<String>();
        var source = Stream.of("a", null, "stop", "ignored").onClose(() -> visits.add("close"));
        try (var head = MoreStreams.takeUntil(source, value -> {
            visits.add(value);
            return "stop".equals(value);
        })) {
            assert visits.isEmpty();
            var values = new ArrayList<String>();
            head.forEachOrdered(values::add);
            assert values.equals(java.util.Arrays.asList("a", null));
        }
        System.out.println("RF_RESULT until " + visits);
        visits.clear();
        try (var head = MoreStreams.takeWhile(Stream.of(1, 3, 2, 4), i -> i < 3)) {
            head.forEachOrdered(n -> visits.add(n.toString()));
        }
        System.out.println("RF_RESULT while " + visits + " " + prefixSize());
        var visited = java.util.Collections.synchronizedList(new ArrayList<Integer>());
        var parallel = Stream.of(1, 2, 3, 4, 5).parallel();
        try (var head = MoreStreams.takeUntil(parallel, n -> {
            visited.add(n);
            return n == 3;
        })) {
            assert head.isParallel();
            var prefix = new ArrayList<Integer>();
            head.iterator().forEachRemaining(prefix::add);
            assert prefix.equals(List.of(1, 2)) && visited.equals(List.of(1, 2, 3)) : visited;
        }

        var bytes = java.nio.ByteBuffer.wrap(new byte[] {1, -1, 2, 3}).position(1).limit(3);
        var slice = MoreStreams.bufferStream(bytes);
        bytes.put(2, (byte) 9);
        assert slice.sum() == 8;
        System.out.println("RF_RESULT bytes " + bytes.position() + " " + bytes.limit());
        var ints = java.nio.IntBuffer.wrap(new int[] {1, 2, 3}, 1, 2);
        var longs = java.nio.LongBuffer.wrap(new long[] {-1, 1L << 35, 0}, 1, 1);
        System.out.println("RF_RESULT buffers " + MoreStreams.bufferStream(ints).sum()
                + " " + MoreStreams.bufferStream(longs).sum());
        assert ints.position() == 1 && longs.position() == 1;
    }

    public static void main(String[] args) {
        distance();
        choices();
        names();
        vectors();
        callbacks();
        pairs();
        streams();
    }
}
